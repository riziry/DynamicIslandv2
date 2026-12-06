// Per-user installer & uninstaller (%LOCALAPPDATA%\Programs\FluxIsland, Start Menu/Desktop .lnk,
// HKCU Uninstall & Run entries). An install from before the rename (Programs\DynamicIsland, which
// v1 shared) is retired at the end of `install` (see migrate.rs).

use crate::app_info::{data_dir, log_write, APP_NAME, VERSION};
use crate::store::{set_startup, to_wide, to_wide_str};
use chrono::Local;
use std::env;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn install_dir() -> PathBuf {
    let base = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Programs").join("FluxIsland")
}

pub fn installed_exe() -> PathBuf {
    install_dir().join("FluxIsland.exe")
}

/// Shortcut names earlier versions used. An install replaces them with the current name instead of
/// leaving a second entry behind, and uninstall removes them too.
const LEGACY_LNK_NAMES: &[&str] = &["Dynamic Island.lnk"];

/// The shortcut's file name: the app's display name (`APP_NAME`), minus characters Windows doesn't
/// allow in file names.
fn lnk_name() -> String {
    let clean: String = APP_NAME.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c)).collect();
    format!("{}.lnk", clean.trim())
}

fn start_menu_dir() -> PathBuf {
    let appdata = env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    appdata.join("Microsoft").join("Windows").join("Start Menu").join("Programs")
}

fn desktop_dir() -> PathBuf {
    let home = env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Desktop")
}

fn start_menu_lnk() -> PathBuf {
    start_menu_dir().join(lnk_name())
}

fn desktop_lnk() -> PathBuf {
    desktop_dir().join(lnk_name())
}

/// Shortcuts in `dir` under an older name (never the current one, should the name come back)
fn legacy_lnks(dir: &Path) -> Vec<PathBuf> {
    let current = lnk_name();
    LEGACY_LNK_NAMES
        .iter()
        .filter(|n| !n.eq_ignore_ascii_case(&current))
        .map(|n| dir.join(n))
        .collect()
}

fn remove_legacy_lnks(dir: &Path) {
    for p in legacy_lnks(dir) {
        let _ = fs::remove_file(p);
    }
}

pub fn running_installed() -> bool {
    let Ok(cur) = env::current_exe().and_then(|p| fs::canonicalize(&p).or(Ok(p))) else {
        return false;
    };
    let inst = installed_exe();
    let inst_canon = fs::canonicalize(&inst).unwrap_or(inst);
    cur.to_string_lossy()
        .eq_ignore_ascii_case(&inst_canon.to_string_lossy())
}

pub fn is_installed() -> bool {
    installed_exe().is_file()
}

pub fn has_desktop_shortcut() -> bool {
    desktop_lnk().is_file() || legacy_lnks(&desktop_dir()).iter().any(|p| p.is_file())
}

/// Returns `Ok(())` on success or `Err(error_message)`.
pub fn install(create_desktop_shortcut: bool) -> Result<(), String> {
    let dir = install_dir();
    fs::create_dir_all(&dir).map_err(|e| {
        log_write(&format!("install mkdir: {}", e));
        e.to_string()
    })?;

    let dst_exe = installed_exe();
    if !running_installed() {
        let cur_exe = env::current_exe().map_err(|e| e.to_string())?;
        fs::copy(&cur_exe, &dst_exe).map_err(|e| {
            log_write(&format!("install copy exe: {}", e));
            e.to_string()
        })?;
        if let Some(src_parent) = cur_exe.parent() {
            let rt_src = if src_parent.join("platforms").is_dir() {
                src_parent.to_path_buf()
            } else if src_parent.join("target").join("release").join("platforms").is_dir() {
                src_parent.join("target").join("release")
            } else if src_parent.join("target").join("debug").join("platforms").is_dir() {
                src_parent.join("target").join("debug")
            } else {
                src_parent.to_path_buf()
            };
            copy_runtime_companion_files(&rt_src, &dir);
            if rt_src != src_parent && src_parent.join("fonts").is_dir() {
                copy_dir_recursive(&src_parent.join("fonts"), &dir.join("fonts"));
            }
        }
    }

    let sm_lnk = start_menu_lnk();
    if let Some(p) = sm_lnk.parent() {
        let _ = fs::create_dir_all(p);
    }
    create_shortcut(&sm_lnk, &dst_exe)?;
    remove_legacy_lnks(&start_menu_dir());

    let dk_lnk = desktop_lnk();
    if create_desktop_shortcut {
        create_shortcut(&dk_lnk, &dst_exe)?;
    } else if dk_lnk.exists() {
        let _ = fs::remove_file(&dk_lnk);
    }
    remove_legacy_lnks(&desktop_dir());

    let total_bytes = dir_size_bytes(&dir);
    write_uninstall_registry(&dir, &dst_exe, total_bytes)?;
    crate::migrate::retire_legacy_install();
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    let _ = fs::create_dir_all(dst);
    let Ok(rd) = fs::read_dir(src) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        let Some(name) = p.file_name() else { continue };
        let target = dst.join(name);
        if p.is_dir() {
            copy_dir_recursive(&p, &target);
        } else if p.is_file() {
            let _ = fs::copy(&p, &target);
        }
    }
}

fn copy_runtime_companion_files(src_dir: &Path, dst_dir: &Path) {
    let Ok(rd) = fs::read_dir(src_dir) else { return };
    const PLUGIN_DIRS: &[&str] = &[
        "fonts",
        // license notices for the bundled Qt / runtime libraries travel with them
        "third-party",
        "platforms",
        "qml",
        "qmltooling",
        "styles",
        "imageformats",
        "iconengines",
        "tls",
        "networkinformation",
        "generic",
    ];
    for entry in rd.flatten() {
        let p = entry.path();
        let Some(fname) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if p.is_dir() {
            if PLUGIN_DIRS.iter().any(|d| d.eq_ignore_ascii_case(fname)) {
                copy_dir_recursive(&p, &dst_dir.join(fname));
            }
        } else if p.is_file() {
            let low = fname.to_ascii_lowercase();
            if low.ends_with(".dll") || low.ends_with(".ico") || low == "qt.conf" || low == "license.txt" {
                let _ = fs::copy(&p, dst_dir.join(fname));
            }
        }
    }
}

fn dir_size_bytes(dir: &Path) -> u64 {
    let mut sum = 0u64;
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                sum += dir_size_bytes(&p);
            } else if let Ok(m) = e.metadata() {
                sum += m.len();
            }
        }
    }
    sum
}

fn create_shortcut(lnk_path: &Path, target_exe: &Path) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| e.to_string())?;
        let target_w = to_wide(target_exe);
        link.SetPath(PCWSTR(target_w.as_ptr()))
            .map_err(|e| e.to_string())?;
        if let Some(wd) = target_exe.parent() {
            let wd_w = to_wide(wd);
            let _ = link.SetWorkingDirectory(PCWSTR(wd_w.as_ptr()));
        }
        let desc_w = to_wide_str(&format!("{} for Windows", APP_NAME));
        let _ = link.SetDescription(PCWSTR(desc_w.as_ptr()));
        let _ = link.SetIconLocation(PCWSTR(target_w.as_ptr()), 0);

        let pf: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        let lnk_w = to_wide(lnk_path);
        pf.Save(PCWSTR(lnk_w.as_ptr()), true)
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn write_uninstall_registry(dir: &Path, exe: &Path, total_bytes: u64) -> Result<(), String> {
    unsafe {
        let mut hkey = HKEY::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\FluxIsland"),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .ok()
        .map_err(|e| e.to_string())?;

        let set_sz = |name: PCWSTR, val: &str| {
            let w = to_wide_str(val);
            let bytes = std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2);
            let _ = RegSetValueExW(hkey, name, 0, REG_SZ, Some(bytes));
        };
        let set_dword = |name: PCWSTR, val: u32| {
            let bytes = val.to_le_bytes();
            let _ = RegSetValueExW(hkey, name, 0, REG_DWORD, Some(&bytes));
        };

        let exe_s = exe.to_string_lossy();
        let dir_s = dir.to_string_lossy();
        let uninst_s = format!("\"{}\" --uninstall", exe_s);
        let date_s = Local::now().format("%Y%m%d").to_string();

        set_sz(w!("DisplayName"), APP_NAME);
        set_sz(w!("DisplayIcon"), &exe_s);
        set_sz(w!("DisplayVersion"), VERSION);
        set_sz(w!("Publisher"), APP_NAME);
        set_sz(w!("InstallLocation"), &dir_s);
        set_sz(w!("UninstallString"), &uninst_s);
        set_sz(w!("InstallDate"), &date_s);
        set_dword(w!("EstimatedSize"), (total_bytes / 1024) as u32);
        set_dword(w!("NoModify"), 1);
        set_dword(w!("NoRepair"), 1);

        let _ = RegCloseKey(hkey);
        Ok(())
    }
}

pub fn uninstall() {
    unsafe {
        let caption_w = to_wide_str(APP_NAME);
        let caption = PCWSTR(caption_w.as_ptr());
        let ask_w = to_wide_str(&format!(
            "Uninstall {}?\n\nThis removes the app, its shortcuts and the start-up entry.",
            APP_NAME
        ));
        let ans = MessageBoxW(None, PCWSTR(ask_w.as_ptr()), caption, MB_YESNO | MB_ICONQUESTION);
        if ans != IDYES {
            return;
        }
        let wipe = MessageBoxW(
            None,
            w!("Also delete your settings, to-dos, shelf and AI chats?\n\nNo keeps them in case you install it again."),
            caption,
            MB_YESNO | MB_ICONQUESTION,
        ) == IDYES;

        // Terminate other FluxIsland.exe processes
        let my_pid = std::process::id();
        let _ = Command::new("taskkill")
            .args([
                "/F",
                "/FI",
                &format!("PID ne {}", my_pid),
                "/IM",
                "FluxIsland.exe",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status();

        set_startup(false, None);
        let _ = fs::remove_file(start_menu_lnk());
        let _ = fs::remove_file(desktop_lnk());
        remove_legacy_lnks(&start_menu_dir());
        remove_legacy_lnks(&desktop_dir());
        let _ = RegDeleteTreeW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\FluxIsland"),
        );

        let ddir = data_dir();
        if wipe {
            let _ = fs::remove_dir_all(&ddir);
        }

        let idir = install_dir();
        let _ = Command::new("cmd.exe")
            .args([
                "/c",
                &format!(
                    "timeout /t 2 /nobreak >nul & rmdir /s /q \"{}\"",
                    idir.display()
                ),
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();

        let done_msg = if wipe {
            format!("{} was removed.", APP_NAME)
        } else {
            format!(
                "{} was removed.\nYour settings are still in {}.",
                APP_NAME,
                ddir.display()
            )
        };
        let done_w = to_wide_str(&done_msg);
        MessageBoxW(None, PCWSTR(done_w.as_ptr()), caption, MB_OK | MB_ICONINFORMATION);
    }
}
