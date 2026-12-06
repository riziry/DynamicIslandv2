//! Moving an install from before the rename (Dynamic Island, up to 2.6.0) over to Flux Island's names.
//!
//! | before                                               | now                                         |
//! |------------------------------------------------------|---------------------------------------------|
//! | `%APPDATA%\DynamicIsland\dynamicisland.conf`         | `%APPDATA%\FluxIsland\fluxisland.conf`      |
//! | `%LOCALAPPDATA%\Programs\DynamicIsland\DynamicIsland.exe` | `%LOCALAPPDATA%\Programs\FluxIsland\FluxIsland.exe` |
//! | HKCU Run value and Uninstall key `DynamicIsland`     | `FluxIsland`                                |
//! | `%LOCALAPPDATA%\Dynamic Island` (Qt's cache)         | `%LOCALAPPDATA%\FluxIsland`                 |
//! | mutex `DynIsland_SingleInstance`                     | `FluxIsland_SingleInstance` (and the old one, held too) |
//!
//! - `take_legacy_mutex` at every start: an old island (v1, or v2 up to 2.6.0) is asked to quit, and
//!   can't start next to this one afterwards.
//! - `data` before anything reads or writes the data folder: at every start (once both mutexes are
//!   held, so nothing is writing to the old folder) and in `--install`. It does its work once.
//! - `carry_over_startup` at every start, `retire_legacy_install` at the end of an install.

use crate::app_info::{data_dir, log_write, APP_NAME};
use crate::store::to_wide_str;
use serde_json::Value;
use std::env;
use std::fs;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE,
};
use windows::Win32::System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK};

const LEGACY_MUTEX: PCWSTR = w!("DynIsland_SingleInstance");
/// The old folder name, in %APPDATA% and in %LOCALAPPDATA%\Programs
const LEGACY_DIR: &str = "DynamicIsland";
const LEGACY_EXE: &str = "DynamicIsland.exe";
const LEGACY_CONF: &str = "dynamicisland.conf";
const LEGACY_RUN_VALUE: PCWSTR = w!("DynamicIsland");
const LEGACY_UNINSTALL_KEY: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\DynamicIsland");
/// Qt's cache folder from before the rename (its application name was "Dynamic Island")
const LEGACY_QT_CACHE: &str = "Dynamic Island";
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn env_dir(var: &str) -> PathBuf {
    env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

pub fn legacy_data_dir() -> PathBuf {
    env_dir("APPDATA").join(LEGACY_DIR)
}

pub fn legacy_install_dir() -> PathBuf {
    env_dir("LOCALAPPDATA").join("Programs").join(LEGACY_DIR)
}

// ---- the old island ------------------------------------------------------------------------------

/// Whether an island from before the rename is running (it holds the old single-instance mutex).
/// Not meaningful once this process holds that mutex itself (`take_legacy_mutex`).
pub fn legacy_island_running() -> bool {
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, LEGACY_MUTEX) } {
        Ok(h) => {
            unsafe {
                let _ = CloseHandle(h);
            }
            true
        }
        Err(_) => false,
    }
}

/// Holds the old single-instance mutex for as long as this island runs. A running old island is
/// asked to quit first (over its own `--ipc`, see `ipc::send`); `None` if it doesn't, after telling
/// the user.
pub fn take_legacy_mutex() -> Option<HANDLE> {
    let asked = Instant::now();
    let mut said_quit = false;
    loop {
        let h = unsafe { CreateMutexW(None, true, LEGACY_MUTEX) }.unwrap_or_default();
        if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
            return Some(h);
        }
        // our handle keeps the old one's mutex alive: let go before asking again
        if !h.0.is_null() {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
        if !said_quit {
            said_quit = crate::ipc::send(&["quit".to_string()]);
        }
        if asked.elapsed() > Duration::from_secs(8) {
            let text = to_wide_str(&format!(
                "An older version of the island (Dynamic Island) is still running.\n\n\
                 Quit it from its tray icon, then start {} again.",
                APP_NAME
            ));
            let title = to_wide_str(APP_NAME);
            unsafe {
                MessageBoxW(None, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_OK | MB_ICONWARNING);
            }
            return None;
        }
        thread::sleep(Duration::from_millis(250));
    }
}

// ---- the data folder -----------------------------------------------------------------------------

/// The first time: %APPDATA%\DynamicIsland becomes %APPDATA%\FluxIsland (renamed when it can be,
/// copied when something holds a file in it open), the config file gets its new name, and paths
/// saved inside that pointed into the old folders point at the new ones. Does nothing once the new
/// folder has settings in it.
pub fn data() {
    remove_legacy_qt_cache();
    let old = legacy_data_dir();
    let new = data_dir();
    if !old.is_dir() || new.join("settings.json").exists() {
        return;
    }
    // something may already have written to the new folder (an error.log): fold it into the old
    // one, so the move below finds no folder in its way
    if new.is_dir() {
        fold_into(&new, &old);
        let _ = fs::remove_dir_all(&new);
    }

    let how = if fs::rename(&old, &new).is_ok() {
        "moved"
    } else {
        let tmp = new.with_extension("moving");
        let _ = fs::remove_dir_all(&tmp);
        match copy_tree(&old, &tmp).and_then(|_| fs::rename(&tmp, &new)) {
            Ok(()) => {
                let _ = fs::write(
                    old.join("MOVED.txt"),
                    format!(
                        "{} keeps its settings in {} now. This folder is an old copy: you can delete it.\r\n",
                        APP_NAME,
                        new.display()
                    ),
                );
                "copied"
            }
            Err(e) => {
                let _ = fs::remove_dir_all(&tmp);
                log_write(&format!(
                    "migrate: couldn't copy {} to {} ({}); the next start tries again",
                    old.display(),
                    new.display(),
                    e
                ));
                return;
            }
        }
    };

    let old_conf = new.join(LEGACY_CONF);
    let conf = crate::config::config_path();
    if old_conf.is_file() && !conf.exists() {
        let _ = fs::rename(&old_conf, &conf);
    }
    let pairs = renames();
    let mut changed = 0;
    if let Ok(rd) = fs::read_dir(&new) {
        for p in rd.flatten().map(|e| e.path()).filter(|p| p.is_file()) {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            let done = match ext.as_str() {
                "conf" => retarget_text_file(&p, &pairs),
                // only the absolute folder paths: chat text that mentions `DynamicIsland.exe` stays
                "json" => retarget_json_file(&p, &pairs[..2]),
                _ => false,
            };
            changed += done as usize;
        }
    }
    log_write(&format!(
        "migrate: {} {} to {} ({} file(s) pointed at the new names)",
        how,
        old.display(),
        new.display(),
        changed
    ));
}

/// The old names and the new ones, in the order they're replaced: the absolute folders first (the
/// JSON files get only those), then the spelled-out folders, the exe and the config file's name.
fn renames() -> Vec<(String, String)> {
    let s = |p: PathBuf| p.to_string_lossy().into_owned();
    vec![
        (s(legacy_data_dir()), s(data_dir())),
        (s(legacy_install_dir()), s(crate::installer::install_dir())),
        (r"%APPDATA%\DynamicIsland".into(), r"%APPDATA%\FluxIsland".into()),
        (r"%LOCALAPPDATA%\Programs\DynamicIsland".into(), r"%LOCALAPPDATA%\Programs\FluxIsland".into()),
        (LEGACY_EXE.into(), "FluxIsland.exe".into()),
        (LEGACY_CONF.into(), crate::config::FILE_NAME.into()),
    ]
}

/// Moves what `from` has and `to` doesn't into `to`; an error.log in both is appended to `to`'s.
fn fold_into(from: &Path, to: &Path) {
    let Ok(rd) = fs::read_dir(from) else { return };
    for p in rd.flatten().map(|e| e.path()) {
        let Some(name) = p.file_name() else { continue };
        let dst = to.join(name);
        if !dst.exists() {
            let _ = fs::rename(&p, &dst);
        } else if name.eq_ignore_ascii_case("error.log") {
            if let (Ok(text), Ok(mut f)) = (fs::read(&p), fs::OpenOptions::new().append(true).open(&dst)) {
                let _ = f.write_all(&text);
            }
        }
    }
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for e in fs::read_dir(src)? {
        let p = e?.path();
        let Some(name) = p.file_name() else { continue };
        if p.is_dir() {
            copy_tree(&p, &dst.join(name))?;
        } else {
            fs::copy(&p, dst.join(name))?;
        }
    }
    Ok(())
}

/// `text` with every old name in `pairs` replaced, ignoring case. A match counts only where a
/// name ends: `DynamicIslandX` or `DynamicIsland2` stay as they are.
pub(crate) fn retarget(text: &str, pairs: &[(String, String)]) -> String {
    let mut out = text.to_string();
    for (from, to) in pairs {
        out = replace_names(&out, from, to);
    }
    out
}

fn ends_a_name(rest: &str) -> bool {
    rest.chars().next().map_or(true, |c| !(c.is_alphanumeric() || c == '_' || c == '-'))
}

fn replace_names(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return text.to_string();
    }
    // ASCII lowercasing keeps every byte where it was, so positions carry over to `text`
    let lower = text.to_ascii_lowercase();
    let needle = from.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(pos) = lower[i..].find(&needle) {
        let (at, end) = (i + pos, i + pos + needle.len());
        out.push_str(&text[i..at]);
        out.push_str(if ends_a_name(&text[end..]) { to } else { &text[at..end] });
        i = end;
    }
    out.push_str(&text[i..]);
    out
}

/// `s` with an old folder at its start replaced, or `None`.
fn retarget_prefix(s: &str, pairs: &[(String, String)]) -> Option<String> {
    for (from, to) in pairs {
        let n = from.len();
        if s.len() >= n && s.is_char_boundary(n) && s[..n].eq_ignore_ascii_case(from) && ends_a_name(&s[n..]) {
            return Some(format!("{}{}", to, &s[n..]));
        }
    }
    None
}

fn retarget_text_file(p: &Path, pairs: &[(String, String)]) -> bool {
    let Ok(text) = fs::read_to_string(p) else { return false };
    let out = retarget(&text, pairs);
    out != text && fs::write(p, out).is_ok()
}

/// Rewrites every string value in a JSON file that starts with one of the old folders.
fn retarget_json_file(p: &Path, pairs: &[(String, String)]) -> bool {
    fn walk(v: &mut Value, pairs: &[(String, String)], changed: &mut bool) {
        match v {
            Value::String(s) => {
                if let Some(n) = retarget_prefix(s, pairs) {
                    *s = n;
                    *changed = true;
                }
            }
            Value::Array(a) => a.iter_mut().for_each(|x| walk(x, pairs, changed)),
            Value::Object(o) => o.values_mut().for_each(|x| walk(x, pairs, changed)),
            _ => {}
        }
    }
    let Ok(text) = fs::read_to_string(p) else { return false };
    let Ok(mut v) = serde_json::from_str::<Value>(&text) else { return false };
    let mut changed = false;
    walk(&mut v, pairs, &mut changed);
    changed
        && serde_json::to_string_pretty(&v)
            .ok()
            .map(|json| fs::write(p, json).is_ok())
            .unwrap_or(false)
}

/// Qt's old cache folder, when it holds nothing but the cache
fn remove_legacy_qt_cache() {
    let dir = env_dir("LOCALAPPDATA").join(LEGACY_QT_CACHE);
    let Ok(rd) = fs::read_dir(&dir) else { return };
    if rd.flatten().all(|e| e.file_name().eq_ignore_ascii_case("cache")) {
        let _ = fs::remove_dir_all(&dir);
    }
}

// ---- start-up entry and the old install ----------------------------------------------------------

fn legacy_run_value_exists() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let ok = RegQueryValueExW(hkey, LEGACY_RUN_VALUE, None, None, None, None).is_ok();
        let _ = RegCloseKey(hkey);
        ok
    }
}

fn delete_legacy_run_value() {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_SET_VALUE, &mut hkey).is_ok() {
            let _ = RegDeleteValueW(hkey, LEGACY_RUN_VALUE);
            let _ = RegCloseKey(hkey);
        }
    }
}

/// An old start-up entry would start the old island at sign-in, on a data folder that has moved:
/// it becomes this version's entry, pointing at the installed copy if there is one.
pub fn carry_over_startup() {
    if !legacy_run_value_exists() {
        return;
    }
    delete_legacy_run_value();
    let target = if crate::installer::is_installed() {
        Some(crate::installer::installed_exe())
    } else {
        None // this copy
    };
    crate::store::set_startup(true, target.as_deref());
    log_write("migrate: start-with-Windows now starts this version");
}

/// After an install put the new copy in place: the old install's start-up entry, Apps & features
/// entry and folder go, so there is one island, one entry and one folder.
pub fn retire_legacy_install() {
    delete_legacy_run_value();
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, LEGACY_UNINSTALL_KEY);
    }
    let dir = legacy_install_dir();
    if !dir.is_dir() {
        return;
    }
    let inside = env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_ascii_lowercase().starts_with(&dir.to_string_lossy().to_ascii_lowercase()))
        .unwrap_or(false);
    if inside {
        return;
    }
    if fs::remove_dir_all(&dir).is_err() {
        // a file still in use (the old island only just quit): try again in a moment, out of process
        let _ = Command::new("cmd.exe")
            .args(["/c", &format!("timeout /t 3 /nobreak >nul & rmdir /s /q \"{}\"", dir.display())])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    log_write(&format!("migrate: removed the old install {}", dir.display()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs() -> Vec<(String, String)> {
        vec![
            (r"C:\Users\A\AppData\Roaming\DynamicIsland".into(), r"C:\Users\A\AppData\Roaming\FluxIsland".into()),
            (r"%APPDATA%\DynamicIsland".into(), r"%APPDATA%\FluxIsland".into()),
            ("DynamicIsland.exe".into(), "FluxIsland.exe".into()),
            ("dynamicisland.conf".into(), "fluxisland.conf".into()),
        ]
    }

    #[test]
    fn retarget_replaces_whole_names_only() {
        let p = pairs();
        assert_eq!(
            retarget(r"#  Run `DynamicIsland.exe --ipc config` (dynamicisland.conf)", &p),
            r"#  Run `FluxIsland.exe --ipc config` (fluxisland.conf)"
        );
        assert_eq!(
            retarget(r"x = c:\users\a\appdata\roaming\dynamicisland\Shelf clips\a.txt", &p),
            r"x = C:\Users\A\AppData\Roaming\FluxIsland\Shelf clips\a.txt"
        );
        // another folder that merely starts the same stays
        assert_eq!(
            retarget(r"C:\Users\A\AppData\Roaming\DynamicIsland2\x", &p),
            r"C:\Users\A\AppData\Roaming\DynamicIsland2\x"
        );
        assert_eq!(retarget("MyDynamicIsland.exe-ish", &p), "MyDynamicIsland.exe-ish");
    }

    #[test]
    fn json_strings_change_only_at_their_start() {
        let p = &pairs()[..1];
        assert_eq!(
            retarget_prefix(r"C:\Users\A\AppData\Roaming\DynamicIsland\ai-images\1.png", p).as_deref(),
            Some(r"C:\Users\A\AppData\Roaming\FluxIsland\ai-images\1.png")
        );
        assert_eq!(retarget_prefix(r"see C:\Users\A\AppData\Roaming\DynamicIsland\x", p), None);
        assert_eq!(retarget_prefix(r"C:\Users\A\AppData\Roaming\DynamicIslandX", p), None);
    }

    #[test]
    fn json_file_round_trip_keeps_other_values() {
        let dir = env::temp_dir().join(format!("fi-migrate-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let f = dir.join("settings.json");
        fs::write(
            &f,
            r#"{"ShelfItems":["C:\\Users\\A\\AppData\\Roaming\\DynamicIsland\\Shelf clips\\a.txt","D:\\x.txt"],"N":3,"T":"DynamicIsland.exe"}"#,
        )
        .unwrap();
        assert!(retarget_json_file(&f, &pairs()[..1]));
        let v: Value = serde_json::from_str(&fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(v["ShelfItems"][0], r"C:\Users\A\AppData\Roaming\FluxIsland\Shelf clips\a.txt");
        assert_eq!(v["ShelfItems"][1], r"D:\x.txt");
        assert_eq!(v["N"], 3);
        assert_eq!(v["T"], "DynamicIsland.exe");
        // nothing left to change: the file isn't written again
        assert!(!retarget_json_file(&f, &pairs()[..1]));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fold_into_keeps_the_old_files_and_appends_the_log() {
        let root = env::temp_dir().join(format!("fi-fold-test-{}", std::process::id()));
        let (from, to) = (root.join("new"), root.join("old"));
        let _ = fs::create_dir_all(&from);
        let _ = fs::create_dir_all(&to);
        fs::write(from.join("error.log"), "b\n").unwrap();
        fs::write(from.join("only-new.txt"), "n").unwrap();
        fs::write(to.join("error.log"), "a\n").unwrap();
        fold_into(&from, &to);
        assert_eq!(fs::read_to_string(to.join("error.log")).unwrap(), "a\nb\n");
        assert_eq!(fs::read_to_string(to.join("only-new.txt")).unwrap(), "n");
        let _ = fs::remove_dir_all(&root);
    }
}
