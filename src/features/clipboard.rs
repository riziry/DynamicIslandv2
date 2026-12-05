//! The clipboard: history of text copies (the Shelf's Clipboard tab; `crate::clipboard` reads and
//! writes the Windows clipboard) and the "Copied" note.
//!
//! Owns the history and the note's timing: our own writes are kept quiet for a moment, and a burst
//! of clipboard updates makes one note.

use crate::clipboard::{ClipHistory, MASK};
use crate::features::toasts::{ToastEvent, PRI_NOTIFICATION};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};

pub struct Clipboard {
    history: ClipHistory,
    /// our own writes until then don't make a "Copied" note
    suppress_until: Instant,
    last_note_at: Instant,
}

impl Clipboard {
    pub fn new(now: Instant) -> Self {
        Self { history: ClipHistory::new(), suppress_until: now, last_note_at: now }
    }

    pub fn history(&self) -> &ClipHistory {
        &self.history
    }

    pub fn history_mut(&mut self) -> &mut ClipHistory {
        &mut self.history
    }

    /// We're about to write the clipboard ourselves: no "Copied" note for it.
    pub fn suppress(&mut self, now: Instant, ms: u64) {
        self.suppress_until = now + Duration::from_millis(ms);
    }

    /// Whether this update gets a "Copied" note: not our own write, and not within 160 ms of the
    /// last note (apps often write several formats one after another).
    pub fn note_due(&mut self, now: Instant) -> bool {
        if now < self.suppress_until
            || now.saturating_duration_since(self.last_note_at) < Duration::from_millis(160)
        {
            return false;
        }
        self.last_note_at = now;
        true
    }
}

/// What the "Copied" note says about `copied` (the text read, and whether it's a password).
/// Without text: files, an image, or nothing worth a note.
pub fn copied_summary(copied: &Option<(String, bool)>) -> Option<(String, String)> {
    match copied {
        Some((_, true)) => Some(("Password copied".to_string(), format!("{}  ·  hidden", MASK))),
        Some((text, false)) => Some(("Copied".to_string(), crate::clipboard::summary(text, false, 48))),
        None => read_clipboard_summary().map(|s| ("Copied".to_string(), s)),
    }
}

pub fn copied_toast(title: String, subtitle: String, accent: String) -> ToastEvent {
    ToastEvent::system("clip", PRI_NOTIFICATION, 1800)
        .glyph("\u{E8C8}")
        .accent(accent)
        .title(title)
        .subtitle(subtitle)
}

/// A history entry was copied again.
pub fn recopied_toast(text: &str, secret: bool, accent: String) -> ToastEvent {
    let (title, sub) = if secret {
        ("Password copied", format!("{}  ·  hidden", MASK))
    } else {
        ("Copied from history", crate::clipboard::summary(text, false, 48))
    };
    copied_toast(title.to_string(), sub, accent)
}

/// A one-line description of what's on the clipboard when it isn't plain text we read.
fn read_clipboard_summary() -> Option<String> {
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
            let ptr = GlobalLock(HGLOBAL(h.0)) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while len < 512 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let raw = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                let _ = GlobalUnlock(HGLOBAL(h.0));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_own_writes_and_bursts_make_no_note() {
        let t0 = Instant::now();
        let mut c = Clipboard::new(t0);
        let t1 = t0 + Duration::from_millis(500);
        c.suppress(t1, 1200);
        assert!(!c.note_due(t1 + Duration::from_millis(100)));
        let t2 = t1 + Duration::from_millis(1300);
        assert!(c.note_due(t2));
        assert!(!c.note_due(t2 + Duration::from_millis(50)));
        assert!(c.note_due(t2 + Duration::from_millis(200)));
    }
}
