// Clipboard history, shown on the Shelf page: the last text copies, newest first, kept in memory
// only. Clicking one copies it again (the user pastes it themselves).
//
// Copies that apps mark as private (password managers set the standard "don't keep in clipboard
// history" formats) are kept too, but as *secret*: the UI shows dots until the user reveals one,
// the "Copied" notification never shows them, and copying one again re-marks it private so other
// clipboard managers (and Windows' own Win+V history) still skip it.
use chrono::{DateTime, Local};
use std::collections::VecDeque;
use windows::core::w;
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};

pub const MAX_ENTRIES: usize = 40;
/// Longer copies are kept cut to this many characters (a log file pasted whole isn't history).
pub const MAX_CHARS: usize = 20_000;
/// What a secret looks like on screen
pub const MASK: &str = "••••••••";

const CF_UNICODETEXT: u32 = 13;

#[derive(Clone, Debug)]
pub struct ClipEntry {
    /// stable for the entry's life: the UI addresses entries by it (indices shift on every copy)
    pub id: u64,
    pub text: String,
    /// marked private by the app that copied it (a password): shown as dots until revealed
    pub secret: bool,
    /// the user pressed the eye on it (forgotten again when the island closes)
    pub revealed: bool,
    pub at: DateTime<Local>,
}

impl ClipEntry {
    /// For a card: the first `max_lines` lines (each trimmed, blank ones dropped), cut at `max`
    /// characters overall. A secret that isn't revealed is only dots.
    pub fn preview(&self, max: usize, max_lines: usize) -> String {
        if self.secret && !self.revealed {
            return MASK.to_string();
        }
        let lines: Vec<String> = self
            .text
            .lines()
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|l| !l.is_empty())
            .take(max_lines)
            .collect();
        let joined = lines.join("\n");
        if joined.chars().count() > max {
            joined.chars().take(max).collect::<String>() + "…"
        } else {
            joined
        }
    }

    pub fn line_count(&self) -> usize {
        self.text.trim_end().lines().count().max(1)
    }

    /// "now", "5 min ago", "2 h ago", "Mon 4 Dec"
    pub fn ago(&self, now: DateTime<Local>) -> String {
        let secs = (now - self.at).num_seconds().max(0);
        match secs {
            0..=59 => "now".into(),
            60..=3599 => format!("{} min ago", secs / 60),
            3600..=86_399 => format!("{} h ago", secs / 3600),
            _ => self.at.format("%a %-d %b").to_string(),
        }
    }
}

/// One line for the "Copied" notification: folded whitespace, cut at `max`; dots for a secret.
pub fn summary(text: &str, secret: bool, max: usize) -> String {
    if secret {
        return MASK.to_string();
    }
    let single = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if single.chars().count() > max {
        single.chars().take(max).collect::<String>() + "…"
    } else {
        single
    }
}

#[derive(Default)]
pub struct ClipHistory {
    items: VecDeque<ClipEntry>,
    next_id: u64,
}

impl ClipHistory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a copy at the front; copying something already in the list moves it to the front
    /// instead of keeping two (and once a text was seen as a secret it stays one). Returns whether
    /// the list changed.
    pub fn push(&mut self, text: String, secret: bool, at: DateTime<Local>) -> bool {
        if text.trim().is_empty() {
            return false;
        }
        let text: String = if text.chars().count() > MAX_CHARS {
            text.chars().take(MAX_CHARS).collect()
        } else {
            text
        };
        if let Some(pos) = self.items.iter().position(|e| e.text == text) {
            let became_secret = secret && !self.items[pos].secret;
            if pos == 0 && !became_secret {
                return false;
            }
            if let Some(mut e) = self.items.remove(pos) {
                e.at = at;
                e.secret |= secret;
                self.items.push_front(e);
            }
            return true;
        }
        self.next_id += 1;
        self.items.push_front(ClipEntry {
            id: self.next_id,
            text,
            secret,
            revealed: false,
            at,
        });
        self.items.truncate(MAX_ENTRIES);
        true
    }

    pub fn by_id(&self, id: u64) -> Option<&ClipEntry> {
        self.items.iter().find(|e| e.id == id)
    }

    /// Shows / hides a secret. Returns whether anything changed.
    pub fn toggle_reveal(&mut self, id: u64) -> bool {
        match self.items.iter_mut().find(|e| e.id == id && e.secret) {
            Some(e) => {
                e.revealed = !e.revealed;
                true
            }
            None => false,
        }
    }

    /// Hides every revealed secret again. Returns whether any was showing.
    pub fn hide_all(&mut self) -> bool {
        let mut any = false;
        for e in self.items.iter_mut().filter(|e| e.revealed) {
            e.revealed = false;
            any = true;
        }
        any
    }

    pub fn remove_id(&mut self, id: u64) -> bool {
        match self.items.iter().position(|e| e.id == id) {
            Some(pos) => self.items.remove(pos).is_some(),
            None => false,
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &ClipEntry> {
        self.items.iter()
    }
}

/// The formats password managers (and Windows) use to say "keep this out of clipboard history".
struct PrivateFormats {
    exclude: u32,
    viewer_ignore: u32,
    can_include: u32,
    cloud: u32,
}

fn private_formats() -> PrivateFormats {
    unsafe {
        PrivateFormats {
            exclude: RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")),
            viewer_ignore: RegisterClipboardFormatW(w!("Clipboard Viewer Ignore")),
            can_include: RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")),
            cloud: RegisterClipboardFormatW(w!("CanUploadToCloudClipboard")),
        }
    }
}

/// The clipboard's text and whether the app that copied it marked it private (a password).
/// None when there's no text.
pub fn read_text() -> Option<(String, bool)> {
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT).is_err() {
            return None;
        }
        let pf = private_formats();
        let mut secret = [pf.exclude, pf.viewer_ignore]
            .iter()
            .any(|&f| f != 0 && IsClipboardFormatAvailable(f).is_ok());

        if OpenClipboard(HWND::default()).is_err() {
            return None;
        }
        // a DWORD 0 in either of these means "keep it out of clipboard history"
        for f in [pf.can_include, pf.cloud] {
            if secret || f == 0 || IsClipboardFormatAvailable(f).is_err() {
                continue;
            }
            if let Ok(h) = GetClipboardData(f) {
                let g = HGLOBAL(h.0);
                let p = GlobalLock(g) as *const u32;
                if !p.is_null() {
                    if GlobalSize(g) >= 4 && *p == 0 {
                        secret = true;
                    }
                    let _ = GlobalUnlock(g);
                }
            }
        }
        let mut out = None;
        if let Ok(h) = GetClipboardData(CF_UNICODETEXT) {
            let g = HGLOBAL(h.0);
            let ptr = GlobalLock(g) as *const u16;
            if !ptr.is_null() {
                // never read past the block, even when it isn't NUL-terminated
                let cap = (GlobalSize(g) / 2).min(MAX_CHARS * 2 + 2);
                let mut len = 0usize;
                while len < cap && *ptr.add(len) != 0 {
                    len += 1;
                }
                let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                let _ = GlobalUnlock(g);
                if !s.trim().is_empty() {
                    out = Some((s.replace("\r\n", "\n"), secret));
                }
            }
        }
        let _ = CloseClipboard();
        out
    }
}

unsafe fn set_global(fmt: u32, bytes: &[u8]) {
    if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)) {
        let ptr = GlobalLock(hmem) as *mut u8;
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
            let _ = GlobalUnlock(hmem);
            let _ = SetClipboardData(fmt, HANDLE(hmem.0));
        }
    }
}

/// Puts a history entry back on the clipboard. A secret goes back marked private, as the password
/// manager had it, so Win+V history and other clipboard tools keep skipping it.
pub fn write(text: &str, secret: bool) {
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        let wide: Vec<u8> = text
            .replace('\n', "\r\n")
            .encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(|u| u.to_le_bytes())
            .collect();
        set_global(CF_UNICODETEXT, &wide);
        if secret {
            let pf = private_formats();
            if pf.exclude != 0 {
                set_global(pf.exclude, &[0]);
            }
            for f in [pf.can_include, pf.cloud] {
                if f != 0 {
                    set_global(f, &0u32.to_le_bytes());
                }
            }
        }
        let _ = CloseClipboard();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(min: i64) -> DateTime<Local> {
        Local::now() - chrono::Duration::minutes(min)
    }

    fn texts(h: &ClipHistory) -> Vec<String> {
        h.iter().map(|e| e.text.clone()).collect()
    }

    #[test]
    fn recopying_moves_to_front_without_duplicates() {
        let mut h = ClipHistory::new();
        assert!(h.push("one".into(), false, t(3)));
        assert!(h.push("two".into(), false, t(2)));
        assert!(!h.push("two".into(), false, t(1)), "same as the newest: no change");
        let id_one = h.iter().nth(1).unwrap().id;
        assert!(h.push("one".into(), false, t(0)));
        assert_eq!(texts(&h), ["one", "two"]);
        assert_eq!(h.iter().next().unwrap().id, id_one, "moving keeps the id");
        assert!(!h.push("   \n ".into(), false, t(0)));
    }

    #[test]
    fn keeps_only_the_newest() {
        let mut h = ClipHistory::new();
        for i in 0..(MAX_ENTRIES + 5) {
            h.push(format!("clip {i}"), false, t(0));
        }
        assert_eq!(h.len(), MAX_ENTRIES);
        assert_eq!(texts(&h)[0], format!("clip {}", MAX_ENTRIES + 4));
    }

    #[test]
    fn secrets_stay_hidden_until_revealed() {
        let mut h = ClipHistory::new();
        h.push("hunter2".into(), true, t(0));
        let id = h.iter().next().unwrap().id;
        assert_eq!(h.by_id(id).unwrap().preview(100, 3), MASK);
        assert!(h.toggle_reveal(id));
        assert_eq!(h.by_id(id).unwrap().preview(100, 3), "hunter2");
        assert!(h.hide_all());
        assert_eq!(h.by_id(id).unwrap().preview(100, 3), MASK);
        assert!(!h.hide_all());
        // copying it back (now without the private flag) keeps it a secret
        h.push("other".into(), false, t(0));
        h.push("hunter2".into(), false, t(0));
        assert!(h.iter().next().unwrap().secret);
        // plain text can't be "revealed"
        let other = h.iter().find(|e| e.text == "other").unwrap().id;
        assert!(!h.toggle_reveal(other));
        // seen as a secret later: becomes one
        h.push("other".into(), true, t(0));
        assert!(h.iter().next().unwrap().secret);
    }

    #[test]
    fn remove_by_id() {
        let mut h = ClipHistory::new();
        h.push("a".into(), false, t(1));
        h.push("b".into(), false, t(0));
        let id_a = h.iter().find(|e| e.text == "a").unwrap().id;
        assert!(h.remove_id(id_a));
        assert!(!h.remove_id(id_a));
        assert_eq!(texts(&h), ["b"]);
    }

    #[test]
    fn previews_and_summaries() {
        let e = ClipEntry {
            id: 1,
            text: "a\n\n  b\tc\nd\ne".into(),
            secret: false,
            revealed: false,
            at: t(0),
        };
        assert_eq!(e.preview(100, 3), "a\nb c\nd");
        assert_eq!(e.line_count(), 5);
        assert_eq!(e.preview(3, 3), "a\nb…");
        assert_eq!(summary("x  y\nz", false, 10), "x y z");
        assert_eq!(summary("secret", true, 10), MASK);
    }
}
