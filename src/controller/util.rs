//! Small helpers: sounds, formatting, the boot id, clipboard summary.

use super::*;

pub(crate) fn middle_trim(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars || max_chars < 5 {
        return s.to_string();
    }
    let head = (max_chars - 1) / 2;
    let tail = max_chars - 1 - head;
    let mut out: String = chars[..head].iter().collect();
    out.push('…');
    out.extend(chars[chars.len() - tail..].iter());
    out
}

pub(crate) fn current_boot_id() -> String {
    let up_secs = unsafe { GetTickCount64() / 1000 };
    let boot_epoch = (Local::now().timestamp() - up_secs as i64) / 60;
    boot_epoch.to_string()
}

pub(crate) fn play_alarm_sound() {
    let wav = r"C:\Windows\Media\Alarm01.wav";
    if Path::new(wav).is_file() {
        let wide = to_wide_str(wav);
        unsafe {
            let _ = PlaySoundW(
                PCWSTR(wide.as_ptr()),
                None,
                SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
            );
        }
    }
}

/// A short, soft cue for a Focus phase change (the alarm is for a finished timer).
pub(crate) fn play_chime_sound() {
    for wav in [
        r"C:WindowsMediaWindows Notify Calendar.wav",
        r"C:WindowsMediaimes.wav",
    ] {
        if Path::new(wav).is_file() {
            let wide = to_wide_str(wav);
            unsafe {
                let _ = PlaySoundW(
                    PCWSTR(wide.as_ptr()),
                    None,
                    SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
                );
            }
            return;
        }
    }
}

/// "25 min", "1 h", "1 h 30 min"
pub(crate) fn fmt_minutes(m: i32) -> String {
    let m = m.max(0);
    match (m / 60, m % 60) {
        (0, r) => format!("{} min", r),
        (h, 0) => format!("{} h", h),
        (h, r) => format!("{} h {} min", h, r),
    }
}

pub(crate) fn stop_alarm_sound() {
    unsafe {
        let _ = PlaySoundW(PCWSTR::null(), None, SND_ASYNC);
    }
}

pub(crate) fn read_clipboard_summary() -> Option<String> {
    unsafe {
        if IsClipboardFormatAvailable(15).is_ok() {
            return Some("Files copied".to_string());
        }
        if IsClipboardFormatAvailable(2).is_ok() || IsClipboardFormatAvailable(8).is_ok() {
            return Some("Image".to_string());
        }
        if IsClipboardFormatAvailable(13).is_err() {
            return None;
        }
        if OpenClipboard(HWND::default()).is_err() {
            return None;
        }
        let mut res = None;
        if let Ok(h) = GetClipboardData(13) {
            let ptr = GlobalLock(windows::Win32::Foundation::HGLOBAL(h.0)) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while len < 512 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let raw = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(h.0));
                let single: String = raw
                    .replace('\r', " ")
                    .replace('\n', " ")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                if !single.is_empty() {
                    if single.chars().count() > 48 {
                        res = Some(single.chars().take(48).collect::<String>() + "…");
                    } else {
                        res = Some(single);
                    }
                }
            }
        }
        let _ = CloseClipboard();
        res
    }
}
