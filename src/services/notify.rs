// Windows UserNotificationListener toast reader, app icons, click-to-focus/launch, & Do Not Disturb.
use crate::gfx::{shell_icon, shell_thumb, BgraImage};
use crate::services::{AppEvent, EventSink};
use std::collections::{HashMap, HashSet};
use std::env;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use windows::core::PCWSTR;
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SetForegroundWindow, ShowWindow, SW_RESTORE,
};

pub struct NotifyService {
    recent_apps: Arc<Mutex<Vec<String>>>,
}

impl NotifyService {
    pub fn new(sink: EventSink) -> Self {
        let recent_apps = Arc::new(Mutex::new(Vec::new()));
        let recent_c = recent_apps.clone();

        thread::spawn(move || {
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(
                    None,
                    windows::Win32::System::Com::COINIT_MULTITHREADED,
                );
            }
            let Ok(nl) = UserNotificationListener::Current() else {
                sink.send(AppEvent::NotifyStatus("not available".to_string()));
                return;
            };
            let mut status = nl
                .GetAccessStatus()
                .unwrap_or(UserNotificationListenerAccessStatus::Unspecified);
            if status != UserNotificationListenerAccessStatus::Allowed {
                if let Ok(op) = nl.RequestAccessAsync() {
                    if let Ok(st) = op.get() {
                        status = st;
                    }
                }
            }
            let status_str = match status {
                UserNotificationListenerAccessStatus::Allowed => "active",
                UserNotificationListenerAccessStatus::Denied => "denied",
                UserNotificationListenerAccessStatus::Unspecified => "not allowed yet",
                _ => "not available",
            };
            sink.send(AppEvent::NotifyStatus(status_str.to_string()));
            if status != UserNotificationListenerAccessStatus::Allowed {
                return;
            }

            let mut seen: HashSet<u32> = HashSet::new();
            let mut icon_cache: HashMap<String, Option<BgraImage>> = HashMap::new();

            // Suppress existing notification history at startup
            if let Ok(list) = nl
                .GetNotificationsAsync(NotificationKinds::Toast)
                .and_then(|o| o.get())
            {
                let mut apps = Vec::new();
                for n in list {
                    if let Ok(id) = n.Id() {
                        seen.insert(id);
                    }
                    if let Ok(ai) = n.AppInfo() {
                        if let Ok(di) = ai.DisplayInfo() {
                            if let Ok(dn) = di.DisplayName() {
                                let s = dn.to_string();
                                if !s.is_empty() && !apps.contains(&s) {
                                    apps.push(s);
                                }
                            }
                        }
                    }
                }
                *recent_c.lock().unwrap() = apps;
            }

            loop {
                thread::sleep(Duration::from_millis(1500));
                let Ok(list) = nl
                    .GetNotificationsAsync(NotificationKinds::Toast)
                    .and_then(|o| o.get())
                else {
                    continue;
                };

                let mut now_ids: HashSet<u32> = HashSet::new();
                let mut apps_distinct: Vec<String> = Vec::new();
                // WinRT DateTime UniversalTime is 100ns ticks since 1601-01-01 UTC
                let now_1601_ticks = current_filetime_ticks();

                for n in list {
                    let Ok(id) = n.Id() else { continue };
                    now_ids.insert(id);

                    let mut app = String::new();
                    let mut aumid = String::new();
                    if let Ok(ai) = n.AppInfo() {
                        if let Ok(au) = ai.AppUserModelId() {
                            aumid = au.to_string();
                        }
                        if let Ok(di) = ai.DisplayInfo() {
                            if let Ok(dn) = di.DisplayName() {
                                app = dn.to_string();
                            }
                        }
                    }
                    if !app.is_empty() && !apps_distinct.contains(&app) {
                        apps_distinct.push(app.clone());
                    }

                    if !seen.insert(id) {
                        continue;
                    }

                    // Stale check (> 90 seconds old)
                    if let Ok(ct) = n.CreationTime() {
                        let age_secs = (now_1601_ticks - ct.UniversalTime) as f64 / 10_000_000.0;
                        if age_secs > 90.0 {
                            continue;
                        }
                    }

                    // Extract ToastGeneric text elements
                    let mut texts: Vec<String> = Vec::new();
                    if let Ok(notif) = n.Notification() {
                        if let Ok(vis) = notif.Visual() {
                            if let Ok(generic_name) = KnownNotificationBindings::ToastGeneric() {
                                if let Ok(binding) = vis.GetBinding(&generic_name) {
                                    if let Ok(els) = binding.GetTextElements() {
                                        for el in els {
                                            if let Ok(t) = el.Text() {
                                                let s = t.to_string().trim().to_string();
                                                if !s.is_empty() {
                                                    texts.push(s);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    let title = texts.first().cloned().unwrap_or_else(|| {
                        if !app.is_empty() {
                            app.clone()
                        } else {
                            "Notification".to_string()
                        }
                    });
                    let mut body = if texts.len() > 1 {
                        texts[1..]
                            .join(" · ")
                            .replace('\r', " ")
                            .replace('\n', " ")
                    } else {
                        String::new()
                    };
                    if body.chars().count() > 220 {
                        body = body.chars().take(220).collect::<String>() + "…";
                    }

                    let icon = if !aumid.is_empty() {
                        icon_cache
                            .entry(aumid.clone())
                            .or_insert_with(|| resolve_app_icon(&aumid))
                            .clone()
                    } else {
                        None
                    };

                    sink.send(AppEvent::AppNotification {
                        app,
                        aumid,
                        title,
                        body,
                        icon,
                    });
                }

                seen.retain(|id| now_ids.contains(id));
                if !apps_distinct.is_empty() {
                    *recent_c.lock().unwrap() = apps_distinct;
                }
            }
        });

        Self { recent_apps }
    }

    pub fn recent_apps(&self) -> Vec<String> {
        self.recent_apps.lock().unwrap().clone()
    }
}

fn current_filetime_ticks() -> i64 {
    // 1601-01-01 to 1970-01-01 is 11644473600 seconds
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (now.as_secs() as i64 + 11_644_473_600) * 10_000_000 + (now.subsec_nanos() as i64 / 100)
}

fn resolve_app_icon(aumid: &str) -> Option<BgraImage> {
    let primary = format!("shell:AppsFolder\\{}", aumid);
    if let Some(img) = shell_thumb(&primary, 64).or_else(|| shell_icon(&primary)) {
        return Some(img);
    }
    if let Some(dash) = aumid.rfind('-') {
        let suffix = &aumid[dash + 1..];
        if !suffix.is_empty() {
            let alt = format!("shell:AppsFolder\\{}", suffix);
            return shell_thumb(&alt, 64).or_else(|| shell_icon(&alt));
        }
    }
    None
}

/// Focuses a running window matching `aumid` or `app_name`, or launches via `AppsFolder` / path.
pub fn open_notification_app(
    aumid: &str,
    app_name: &str,
    known_aumids: &HashMap<String, String>,
    self_pid: u32,
) {
    if focus_running_app(aumid, app_name, self_pid) {
        return;
    }
    let mut candidates = vec![aumid.to_string()];
    if let Some(dash) = aumid.rfind('-') {
        candidates.push(aumid[dash + 1..].to_string());
    }
    for id in &candidates {
        if !id.is_empty() && known_aumids.contains_key(&id.to_ascii_lowercase()) {
            let _ = Command::new("explorer.exe")
                .arg(format!("shell:AppsFolder\\{}", id))
                .spawn();
            return;
        }
    }
    if let Some(exe_path) = expand_aumid_path(aumid) {
        if Path::new(&exe_path).is_file() {
            let _ = Command::new(&exe_path).spawn();
        }
    }
}

fn expand_aumid_path(aumid: &str) -> Option<String> {
    let replacements = [
        ("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}", "SystemRoot", Some("System32")),
        ("{F38BF404-1D43-42F2-9305-67DE0B28FC23}", "SystemRoot", None),
        ("{6D809377-6AF0-444B-8957-A3773F02200E}", "ProgramFiles", None),
        ("{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}", "ProgramFiles(x86)", None),
    ];
    for (guid, env_key, sub) in replacements {
        if aumid.len() >= guid.len() && aumid[..guid.len()].eq_ignore_ascii_case(guid) {
            if let Some(base) = env::var_os(env_key) {
                let mut p = std::path::PathBuf::from(base);
                if let Some(s) = sub {
                    p = p.join(s);
                }
                let rest = aumid[guid.len()..].trim_start_matches('\\');
                return Some(p.join(rest).to_string_lossy().into_owned());
            }
        }
    }
    if Path::new(aumid).is_file() {
        Some(aumid.to_string())
    } else {
        None
    }
}

struct FocusCtx {
    target_path: Option<String>,
    app_low: String,
    app_nospace: String,
    self_pid: u32,
    found: Option<HWND>,
}

fn focus_running_app(aumid: &str, app_name: &str, self_pid: u32) -> bool {
    let mut ctx = FocusCtx {
        target_path: expand_aumid_path(aumid).map(|s| s.to_ascii_lowercase()),
        app_low: app_name.trim().to_ascii_lowercase(),
        app_nospace: app_name.trim().to_ascii_lowercase().replace(' ', ""),
        self_pid,
        found: None,
    };

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut FocusCtx);
        if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) <= 0 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.self_pid {
            return BOOL(1);
        }
        if let Ok(hproc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 520];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(
                hproc,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok()
            {
                let full = String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase();
                let stem = Path::new(&full)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let path_hit = ctx
                    .target_path
                    .as_ref()
                    .map(|tp| tp == &full)
                    .unwrap_or(false);
                let name_hit = stem.len() >= 3
                    && !ctx.app_low.is_empty()
                    && (ctx.app_low.contains(&stem) || stem.contains(&ctx.app_nospace));
                if path_hit || name_hit {
                    ctx.found = Some(hwnd);
                    let _ = windows::Win32::Foundation::CloseHandle(hproc);
                    return BOOL(0);
                }
            }
            let _ = windows::Win32::Foundation::CloseHandle(hproc);
        }
        BOOL(1)
    }

    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut FocusCtx as isize));
        if let Some(hwnd) = ctx.found {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
            let _ = PCWSTR::null();
            return true;
        }
    }
    false
}
