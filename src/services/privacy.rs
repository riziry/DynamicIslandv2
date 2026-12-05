// Which apps are using the camera or the microphone right now, for the island's privacy dots
// (green = camera, orange = microphone, like a phone's status bar).
//
// Windows keeps this in the capability consent store: every app that has used a device gets a key
// under ConsentStore\<device> (desktop apps under NonPackaged, by exe path with '#' for '\') with
// LastUsedTimeStart / LastUsedTimeStop FILETIMEs; Stop is 0 while the device is in use. The thread
// sleeps on a registry change notification, so it costs nothing while nothing changes.
use super::{AppEvent, EventSink};
use std::collections::HashMap;
use std::ffi::c_void;
use std::thread;
use std::time::Duration;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, WAIT_FAILED};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegNotifyChangeKeyValue, RegOpenKeyExW, RegQueryValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

const STORE: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore");

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrivacyState {
    /// friendly names of the apps using each device, sorted
    pub camera: Vec<String>,
    pub mic: Vec<String>,
}

pub fn start_privacy_monitor(sink: EventSink) {
    let _ = thread::Builder::new()
        .name("privacy-watch".into())
        .spawn(move || run(sink));
}

fn run(sink: EventSink) {
    let mut names: HashMap<String, String> = HashMap::new();
    let mut last: Option<PrivacyState> = None;
    unsafe {
        let mut root = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, STORE, 0, KEY_READ | KEY_NOTIFY, &mut root).is_err() {
            return;
        }
        let Ok(event) = CreateEventW(None, false, false, PCWSTR::null()) else {
            let _ = RegCloseKey(root);
            return;
        };
        loop {
            // arm before reading, so a change during the scan isn't missed
            let armed = RegNotifyChangeKeyValue(
                root,
                true,
                REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME,
                event,
                true,
            )
            .is_ok();
            let now = PrivacyState {
                camera: in_use(root, w!("webcam"), &mut names),
                mic: in_use(root, w!("microphone"), &mut names),
            };
            if last.as_ref() != Some(&now) {
                sink.send(AppEvent::PrivacyChanged(now.clone()));
                last = Some(now);
            }
            // The notification is the real trigger; the timeout is a safety net in case it was
            // missed (it can't be re-armed if the key was recreated).
            let r = WaitForSingleObject(event, if armed { 30_000 } else { 3_000 });
            if r == WAIT_FAILED {
                break;
            }
            // apps write Start, then Stop, then the next Start in a burst: let it settle
            thread::sleep(Duration::from_millis(350));
        }
        let _ = CloseHandle(event);
        let _ = RegCloseKey(root);
    }
}

/// Apps using one device right now (packaged apps directly under it, desktop apps under NonPackaged).
unsafe fn in_use(root: HKEY, device: PCWSTR, names: &mut HashMap<String, String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut dev = HKEY::default();
    if RegOpenKeyExW(root, device, 0, KEY_READ, &mut dev).is_err() {
        return out;
    }
    for sub in subkeys(dev) {
        if sub.eq_ignore_ascii_case("NonPackaged") {
            let mut np = HKEY::default();
            let wide = wide(&sub);
            if RegOpenKeyExW(dev, PCWSTR(wide.as_ptr()), 0, KEY_READ, &mut np).is_ok() {
                for app in subkeys(np) {
                    if is_active(np, &app) && !is_self(&app) {
                        let n = names
                            .entry(app.clone())
                            .or_insert_with(|| desktop_name(&app))
                            .clone();
                        out.push(n);
                    }
                }
                let _ = RegCloseKey(np);
            }
        } else if is_active(dev, &sub) {
            let n = names
                .entry(sub.clone())
                .or_insert_with(|| packaged_name(&sub))
                .clone();
            out.push(n);
        }
    }
    let _ = RegCloseKey(dev);
    out.sort();
    out.dedup();
    out
}

unsafe fn subkeys(key: HKEY) -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = vec![0u16; 512];
    let mut i = 0u32;
    loop {
        let mut len = buf.len() as u32;
        let r = RegEnumKeyExW(
            key,
            i,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
            None,
            PWSTR::null(),
            None,
            None,
        );
        if r.is_err() {
            break;
        }
        out.push(String::from_utf16_lossy(&buf[..len as usize]));
        i += 1;
    }
    out
}

unsafe fn qword(key: HKEY, sub: &str, value: PCWSTR) -> Option<u64> {
    let mut k = HKEY::default();
    let wide = wide(sub);
    if RegOpenKeyExW(key, PCWSTR(wide.as_ptr()), 0, KEY_READ, &mut k).is_err() {
        return None;
    }
    let mut v = 0u64;
    let mut size = 8u32;
    let ok = RegQueryValueExW(
        k,
        value,
        None,
        None,
        Some(&mut v as *mut u64 as *mut u8),
        Some(&mut size),
    )
    .is_ok();
    let _ = RegCloseKey(k);
    ok.then_some(v)
}

unsafe fn is_active(key: HKEY, sub: &str) -> bool {
    let start = qword(key, sub, w!("LastUsedTimeStart")).unwrap_or(0);
    let stop = qword(key, sub, w!("LastUsedTimeStop"));
    start != 0 && stop == Some(0)
}

/// Our own audio capture (the visualizer listens to the speakers, not the mic, but be safe).
fn is_self(app_key: &str) -> bool {
    app_key
        .rsplit('#')
        .next()
        .is_some_and(|f| f.eq_ignore_ascii_case("DynamicIsland.exe"))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// "C:#Program Files#Zoom#bin#Zoom.exe" → the exe's description ("Zoom Workplace"), else "Zoom".
fn desktop_name(key: &str) -> String {
    let path = key.replace('#', "\\");
    if let Some(d) = file_description(&path) {
        return d;
    }
    let file = path.rsplit('\\').next().unwrap_or(&path);
    let stem = file.strip_suffix(".exe").or_else(|| file.strip_suffix(".EXE")).unwrap_or(file);
    let mut c = stem.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => "An app".into(),
    }
}

/// "Microsoft.WindowsCamera_8wekyb3d8bbwe" → "Windows Camera"
pub fn packaged_name(key: &str) -> String {
    let family = key.split('_').next().unwrap_or(key);
    let mut last = family.rsplit('.').next().unwrap_or(family).to_string();
    if last.is_empty() {
        last = family.to_string();
    }
    // split CamelCase: "WindowsCamera" → "Windows Camera", keep "MSTeams"
    let chars: Vec<char> = last.chars().collect();
    let mut out = String::new();
    for (i, &ch) in chars.iter().enumerate() {
        if i > 0
            && ch.is_uppercase()
            && (chars[i - 1].is_lowercase()
                || chars.get(i + 1).is_some_and(|n| n.is_lowercase()) && chars[i - 1].is_uppercase())
        {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

/// The FileDescription in an exe's version info ("Google Chrome", "Discord").
fn file_description(path: &str) -> Option<String> {
    unsafe {
        let wpath = wide(path);
        let mut handle = 0u32;
        let sz = GetFileVersionInfoSizeW(PCWSTR(wpath.as_ptr()), Some(&mut handle));
        if sz == 0 {
            return None;
        }
        let mut buf = vec![0u8; sz as usize];
        GetFileVersionInfoW(PCWSTR(wpath.as_ptr()), 0, sz, buf.as_mut_ptr() as *mut c_void).ok()?;
        // the first language/codepage pair it lists
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let trans = wide("\\VarFileInfo\\Translation");
        let (lang, cp) = if VerQueryValueW(
            buf.as_ptr() as *const c_void,
            PCWSTR(trans.as_ptr()),
            &mut ptr,
            &mut len,
        )
        .as_bool()
            && !ptr.is_null()
            && len >= 4
        {
            let p = ptr as *const u16;
            (*p, *p.add(1))
        } else {
            (0x0409, 0x04B0)
        };
        let q = wide(&format!(
            "\\StringFileInfo\\{:04x}{:04x}\\FileDescription",
            lang, cp
        ));
        ptr = std::ptr::null_mut();
        len = 0;
        if !VerQueryValueW(
            buf.as_ptr() as *const c_void,
            PCWSTR(q.as_ptr()),
            &mut ptr,
            &mut len,
        )
        .as_bool()
            || ptr.is_null()
            || len == 0
        {
            return None;
        }
        let s = std::slice::from_raw_parts(ptr as *const u16, len as usize);
        let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
        let d = String::from_utf16_lossy(&s[..end]).trim().to_string();
        // some exes describe themselves as "Application" or leave it blank
        (!d.is_empty() && d.len() <= 48 && !d.eq_ignore_ascii_case("application")).then_some(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_names_read_like_names() {
        assert_eq!(packaged_name("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "Windows Camera");
        assert_eq!(packaged_name("MSTeams_8wekyb3d8bbwe"), "MS Teams");
        assert_eq!(packaged_name("Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe"), "Windows Sound Recorder");
        assert_eq!(packaged_name("Zoom"), "Zoom");
    }

    #[test]
    fn our_own_exe_is_ignored() {
        assert!(is_self("C:#Users#me#AppData#Local#Programs#DynamicIsland#DynamicIsland.exe"));
        assert!(!is_self("C:#Program Files#Zoom#bin#Zoom.exe"));
    }

    #[test]
    fn desktop_name_falls_back_to_the_file_name() {
        assert_eq!(desktop_name("Z:#nowhere#obs64.exe"), "Obs64");
    }

    // reads this PC's consent store: `cargo test live_privacy -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_privacy() {
        unsafe {
            let mut root = HKEY::default();
            assert!(RegOpenKeyExW(HKEY_CURRENT_USER, STORE, 0, KEY_READ, &mut root).is_ok());
            for dev in [w!("webcam"), w!("microphone")] {
                let mut d = HKEY::default();
                assert!(RegOpenKeyExW(root, dev, 0, KEY_READ, &mut d).is_ok());
                let mut names = HashMap::new();
                println!("{}: in use {:?}", dev.to_string().unwrap(), in_use(root, dev, &mut names));
                for sub in subkeys(d) {
                    let start = qword(d, &sub, w!("LastUsedTimeStart"));
                    let stop = qword(d, &sub, w!("LastUsedTimeStop"));
                    println!("  {} -> {:?} start={:?} stop={:?}", sub, packaged_name(&sub), start, stop);
                }
                let _ = RegCloseKey(d);
            }
            let _ = RegCloseKey(root);
        }
    }
}
