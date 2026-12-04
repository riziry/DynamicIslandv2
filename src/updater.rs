// GitHub Releases self-updater: checks latest release, downloads .zip/.exe,
// verifies stamped PE ProductVersion, swaps running DynamicIsland.exe -> .old, and restarts.

use crate::app_info::{http_agent_builder, log_write, REPO, USER_AGENT, VERSION};
use crate::services::{AppEvent, EventSink};
use crate::store::{strip_bom, to_wide};
use serde_json::Value;
use std::env;
use std::ffi::c_void;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    Installing,
    Error,
}

#[derive(Clone, Debug)]
pub struct UpdaterSnapshot {
    pub state: UpdateState,
    pub latest_version: String,
    pub page_url: String,
    pub asset_url: String,
    pub asset_name: String,
    pub error: String,
    pub progress: f64,
    pub last_check: Option<Instant>,
}

impl Default for UpdaterSnapshot {
    fn default() -> Self {
        Self {
            state: UpdateState::Idle,
            latest_version: String::new(),
            page_url: String::new(),
            asset_url: String::new(),
            asset_name: String::new(),
            error: String::new(),
            progress: 0.0,
            last_check: None,
        }
    }
}

pub struct Updater {
    inner: Arc<Mutex<UpdaterSnapshot>>,
    sink: EventSink,
}

impl Updater {
    pub fn new(sink: EventSink) -> Self {
        Self {
            inner: Arc::new(Mutex::new(UpdaterSnapshot::default())),
            sink,
        }
    }

    pub fn snapshot(&self) -> UpdaterSnapshot {
        self.inner.lock().unwrap().clone()
    }

    pub fn is_busy(&self) -> bool {
        let st = self.inner.lock().unwrap().state;
        matches!(
            st,
            UpdateState::Checking | UpdateState::Downloading | UpdateState::Installing
        )
    }

    /// True when a release repository is configured (see `app_info::REPO`).
    pub fn has_source() -> bool {
        !REPO.trim().is_empty()
    }

    pub fn check_async(&self, announce_on_island: bool) {
        if !Self::has_source() {
            crate::app_info::log_trace("updater: no release source configured (app_info::REPO); skipping check");
            return;
        }
        if self.is_busy() {
            return;
        }
        {
            let mut g = self.inner.lock().unwrap();
            g.state = UpdateState::Checking;
            g.error.clear();
        }
        self.sink.send(AppEvent::UpdaterStateChanged);

        let inner = self.inner.clone();
        let sink = self.sink.clone();
        thread::spawn(move || {
            match check_github_latest() {
                Ok((latest, page_url, asset_url, asset_name)) => {
                    let newer = is_newer(&latest, VERSION);
                    let mut g = inner.lock().unwrap();
                    g.latest_version = latest.clone();
                    g.page_url = page_url;
                    g.asset_url = asset_url;
                    g.asset_name = asset_name;
                    g.state = if newer {
                        UpdateState::Available
                    } else {
                        UpdateState::UpToDate
                    };
                    g.last_check = Some(Instant::now());
                    drop(g);
                    sink.send(AppEvent::UpdaterStateChanged);
                    if newer && announce_on_island {
                        sink.send(AppEvent::UpdaterAutoFound(latest));
                    }
                }
                Err(msg) => {
                    log_write(&format!("update check: {}", msg));
                    let mut g = inner.lock().unwrap();
                    g.error = msg;
                    g.state = UpdateState::Error;
                    g.last_check = Some(Instant::now());
                    drop(g);
                    sink.send(AppEvent::UpdaterStateChanged);
                }
            }
        });
    }

    pub fn install_async(&self) {
        if !Self::has_source() {
            return;
        }
        let (asset_url, asset_name, latest_ver) = {
            let mut g = self.inner.lock().unwrap();
            if matches!(
                g.state,
                UpdateState::Checking | UpdateState::Downloading | UpdateState::Installing
            ) || g.asset_url.is_empty()
            {
                return;
            }
            g.progress = 0.0;
            g.state = UpdateState::Downloading;
            g.error.clear();
            (
                g.asset_url.clone(),
                g.asset_name.clone(),
                g.latest_version.clone(),
            )
        };
        self.sink.send(AppEvent::UpdaterStateChanged);

        let inner = self.inner.clone();
        let sink = self.sink.clone();
        thread::spawn(move || {
            let res = perform_install(&asset_url, &asset_name, &latest_ver, |pct_f| {
                let mut g = inner.lock().unwrap();
                let old_pct = (g.progress * 100.0) as i32;
                let new_pct = (pct_f * 100.0) as i32;
                g.progress = pct_f;
                if new_pct != old_pct {
                    drop(g);
                    sink.send(AppEvent::UpdaterStateChanged);
                }
            });

            match res {
                Ok(()) => {
                    {
                        let mut g = inner.lock().unwrap();
                        g.state = UpdateState::Installing;
                    }
                    sink.send(AppEvent::UpdaterStateChanged);
                    sink.send(AppEvent::UpdaterRestart);
                }
                Err(msg) => {
                    log_write(&format!("update install: {}", msg));
                    let mut g = inner.lock().unwrap();
                    g.error = msg;
                    g.state = UpdateState::Error;
                    drop(g);
                    sink.send(AppEvent::UpdaterStateChanged);
                }
            }
        });
    }
}

fn check_github_latest() -> Result<(String, String, String, String), String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", REPO);
    let agent = http_agent_builder()
        .timeout(Duration::from_secs(15))
        .user_agent(USER_AGENT)
        .build();
    let resp = match agent
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => {
            // (also what a repository that isn't public yet answers)
            return Err(format!("No release published on github.com/{} yet.", REPO))
        }
        Err(ureq::Error::Status(403, _)) => {
            return Err("GitHub rate limit reached. Try again in a while.".to_string())
        }
        Err(_) => return Err("Couldn't reach GitHub. Check your connection.".to_string()),
    };
    let raw = resp.into_string().map_err(|e| e.to_string())?;
    let val: Value =
        serde_json::from_str(strip_bom(&raw)).map_err(|_| "Unexpected answer from GitHub".to_string())?;

    let latest = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim_start_matches(['v', 'V'])
        .to_string();
    let page_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let mut asset_url = String::new();
    let mut asset_name = String::new();
    if let Some(assets) = val.get("assets").and_then(|a| a.as_array()) {
        let pick = assets
            .iter()
            .find(|a| {
                a.get("name")
                    .and_then(|n| n.as_str())
                    .map(|n| n.to_ascii_lowercase().ends_with(".zip"))
                    .unwrap_or(false)
            })
            .or_else(|| {
                // only a bare app exe: never the installer (DynamicIsland-Setup-v*.exe), which
                // carries the same version and would otherwise be copied over the app itself
                assets.iter().find(|a| {
                    a.get("name")
                        .and_then(|n| n.as_str())
                        .map(|n| n.eq_ignore_ascii_case("DynamicIsland.exe"))
                        .unwrap_or(false)
                })
            });
        if let Some(p) = pick {
            asset_url = p
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            asset_name = p
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
        }
    }
    Ok((latest, page_url, asset_url, asset_name))
}

fn perform_install<F>(
    asset_url: &str,
    asset_name: &str,
    latest_ver: &str,
    mut on_prog: F,
) -> Result<(), String>
where
    F: FnMut(f64),
{
    let work = env::temp_dir().join("DynamicIsland-update");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;

    let fname = if !asset_name.is_empty() {
        Path::new(asset_name)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("update.zip")
    } else {
        "update.zip"
    };
    let dl_path = work.join(fname);

    let agent = http_agent_builder()
        .timeout(Duration::from_secs(120))
        .user_agent(USER_AGENT)
        .build();
    let resp = agent
        .get(asset_url)
        .call()
        .map_err(|_| "Couldn't reach GitHub. Check your connection.".to_string())?;
    let total = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);

    {
        let mut f = File::create(&dl_path).map_err(|e| e.to_string())?;
        let mut rd = resp.into_reader();
        let mut buf = [0u8; 65536];
        let mut got = 0u64;
        loop {
            let n = rd.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            got += n as u64;
            if total > 0 {
                on_prog((got as f64 / total as f64).clamp(0.0, 1.0));
            }
        }
    }

    let (new_exe, new_fonts) = if fname.to_ascii_lowercase().ends_with(".zip") {
        let ex_dir = work.join("x");
        extract_zip(&dl_path, &ex_dir)?;
        let exe = find_file_recursive(&ex_dir, "dynamicisland.exe")
            .ok_or_else(|| "The release zip has no DynamicIsland.exe".to_string())?;
        let fonts = exe
            .parent()
            .map(|p| p.join("fonts"))
            .filter(|p| p.is_dir());
        (exe, fonts)
    } else {
        (dl_path, None)
    };

    let got_ver = exe_version(&new_exe);
    if !is_newer(&got_ver, VERSION) {
        return Err(format!(
            "The v{} download contains {}, not v{}. Nothing was changed; the release needs a fresh build.",
            latest_ver,
            if got_ver.is_empty() {
                "an older build".to_string()
            } else {
                format!("version {}", got_ver)
            },
            latest_ver
        ));
    }

    let cur_exe = env::current_exe().map_err(|e| e.to_string())?;
    let cur_dir = cur_exe
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let mut old_exe = PathBuf::from(format!("{}.old", cur_exe.display()));
    if old_exe.exists() && fs::remove_file(&old_exe).is_err() {
        old_exe = PathBuf::from(format!(
            "{}.{}.old",
            cur_exe.display(),
            std::process::id()
        ));
    }

    fs::rename(&cur_exe, &old_exe).map_err(|_| {
        "No permission to replace the app files. Install it through the setup wizard first."
            .to_string()
    })?;
    if let Err(e) = fs::copy(&new_exe, &cur_exe) {
        let _ = fs::rename(&old_exe, &cur_exe);
        return Err(e.to_string());
    }

    if let Some(src_fonts) = new_fonts {
        let dst_fonts = cur_dir.join("fonts");
        let _ = fs::create_dir_all(&dst_fonts);
        if let Ok(rd) = fs::read_dir(&src_fonts) {
            for entry in rd.flatten() {
                let src = entry.path();
                if !src.is_file() {
                    continue;
                }
                let Some(fnm) = src.file_name() else { continue };
                let dst = dst_fonts.join(fnm);
                let same_len = fs::metadata(&dst)
                    .ok()
                    .zip(fs::metadata(&src).ok())
                    .map(|(a, b)| a.len() == b.len())
                    .unwrap_or(false);
                if !same_len {
                    let _ = fs::copy(&src, &dst);
                }
            }
        }
    }

    let _ = fs::remove_dir_all(&work);
    Ok(())
}

fn extract_zip(zip_file: &Path, dst_dir: &Path) -> Result<(), String> {
    let f = File::open(zip_file).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out = dst_dir.join(rel);
        if entry.is_dir() {
            let _ = fs::create_dir_all(&out);
        } else {
            if let Some(p) = out.parent() {
                let _ = fs::create_dir_all(p);
            }
            let mut outfile = File::create(&out).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut outfile).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn find_file_recursive(dir: &Path, lower_name: &str) -> Option<PathBuf> {
    let rd = fs::read_dir(dir).ok()?;
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(found) = find_file_recursive(&p, lower_name) {
                return Some(found);
            }
        } else if p
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.eq_ignore_ascii_case(lower_name))
            .unwrap_or(false)
        {
            return Some(p);
        }
    }
    None
}

pub fn cleanup_old() {
    let Ok(cur) = env::current_exe() else { return };
    let Some(dir) = cur.parent() else { return };
    let Some(stem) = cur.file_name().and_then(|s| s.to_str()) else {
        return;
    };
    let prefix = stem.to_ascii_lowercase();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                let low = name.to_ascii_lowercase();
                if low.starts_with(&prefix) && low.ends_with(".old") {
                    let _ = fs::remove_file(p);
                }
            }
        }
    }
}

pub fn exe_version(path: &Path) -> String {
    unsafe {
        let wide = to_wide(path);
        let mut handle = 0u32;
        let sz = GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), Some(&mut handle));
        if sz == 0 {
            return String::new();
        }
        let mut buf = vec![0u8; sz as usize];
        if GetFileVersionInfoW(PCWSTR(wide.as_ptr()), 0, sz, buf.as_mut_ptr() as *mut c_void)
            .is_err()
        {
            return String::new();
        }
        let sub_block: Vec<u16> = vec![b'\\' as u16, 0];
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        if !VerQueryValueW(
            buf.as_ptr() as *const c_void,
            PCWSTR(sub_block.as_ptr()),
            &mut ptr,
            &mut len,
        )
        .as_bool()
            || ptr.is_null()
            || (len as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>()
        {
            return String::new();
        }
        let ffi = &*(ptr as *const VS_FIXEDFILEINFO);
        let major = ffi.dwProductVersionMS >> 16;
        let minor = ffi.dwProductVersionMS & 0xFFFF;
        let patch = ffi.dwProductVersionLS >> 16;
        let build = ffi.dwProductVersionLS & 0xFFFF;
        if major == 0 && minor == 0 && patch == 0 && build == 0 {
            String::new()
        } else if build == 0 {
            format!("{}.{}.{}", major, minor, patch)
        } else {
            format!("{}.{}.{}.{}", major, minor, patch, build)
        }
    }
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    let parse_v = |s: &str| -> Option<Vec<u32>> {
        let cleaned: String = s
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let trimmed = cleaned.trim_matches('.');
        if trimmed.is_empty() {
            return None;
        }
        let mut parts: Vec<u32> = trimmed
            .split('.')
            .map(|p| p.parse::<u32>().ok())
            .collect::<Option<Vec<_>>>()?;
        while parts.len() < 4 {
            parts.push(0);
        }
        Some(parts)
    };
    let (Some(a), Some(b)) = (parse_v(latest), parse_v(current)) else {
        return false;
    };
    a > b
}
