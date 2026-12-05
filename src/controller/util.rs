//! Small helpers: sounds and the boot id.

use crate::store::to_wide_str;
use chrono::Local;
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};
use windows::Win32::System::SystemInformation::GetTickCount64;

/// Minutes since the epoch at which Windows booted: the welcome shows once per boot.
pub(crate) fn current_boot_id() -> String {
    let up_secs = unsafe { GetTickCount64() / 1000 };
    let boot_epoch = (Local::now().timestamp() - up_secs as i64) / 60;
    boot_epoch.to_string()
}

/// Plays the first of these sound files that exists (asynchronously).
fn play_first(wavs: &[&str]) {
    for wav in wavs {
        if Path::new(wav).is_file() {
            let wide = to_wide_str(wav);
            unsafe {
                let _ = PlaySoundW(PCWSTR(wide.as_ptr()), None, SND_FILENAME | SND_ASYNC | SND_NODEFAULT);
            }
            return;
        }
    }
}

pub(crate) fn play_alarm_sound() {
    play_first(&[r"C:\Windows\Media\Alarm01.wav"]);
}

/// A short, soft cue for a Focus phase change (the alarm is for a finished timer).
pub(crate) fn play_chime_sound() {
    play_first(&[r"C:\Windows\Media\Windows Notify Calendar.wav", r"C:\Windows\Media\chimes.wav"]);
}

pub(crate) fn stop_alarm_sound() {
    unsafe {
        let _ = PlaySoundW(PCWSTR::null(), None, SND_ASYNC);
    }
}
