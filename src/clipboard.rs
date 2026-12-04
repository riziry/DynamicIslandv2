// Clipboard history, shown on the Shelf page: the last things copied (text and images), newest
// first. Kept in memory only (never written to disk unless the user saves one to the Shelf), and
// copies that apps mark as private (password managers set the standard "don't keep in clipboard
// history" formats) are left out.
use crate::gfx::BgraImage;
use chrono::{DateTime, Local};
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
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
/// Images are big (a 4K screenshot is ~33 MB as a bitmap): only the newest few are kept.
pub const MAX_IMAGES: usize = 8;
/// Longer copies are kept cut to this many characters (a log file pasted whole isn't history).
pub const MAX_CHARS: usize = 20_000;
/// Bitmaps larger than this aren't kept at all.
const MAX_DIB_BYTES: usize = 96 * 1024 * 1024;
const THUMB_PX: u32 = 280;

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;

#[derive(Clone)]
pub struct ClipImage {
    pub width: u32,
    pub height: u32,
    /// the bitmap as it was on the clipboard (put back as-is when pasted)
    pub dib: Vec<u8>,
    /// the "PNG" format, when the app that copied it offered one (keeps transparency)
    pub png: Option<Vec<u8>>,
    pub thumb: Arc<BgraImage>,
    pub hash: u64,
}

impl std::fmt::Debug for ClipImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ClipImage({}x{}, {} bytes)", self.width, self.height, self.dib.len())
    }
}

#[derive(Clone)]
pub enum ClipData {
    Text(String),
    Image(Arc<ClipImage>),
}

#[derive(Clone)]
pub struct ClipEntry {
    /// stable for the entry's life: the UI addresses entries by it (indices shift on every copy)
    pub id: u64,
    pub data: ClipData,
    pub at: DateTime<Local>,
}

impl ClipEntry {
    pub fn text(&self) -> Option<&str> {
        match &self.data {
            ClipData::Text(t) => Some(t),
            ClipData::Image(_) => None,
        }
    }

    pub fn image(&self) -> Option<&Arc<ClipImage>> {
        match &self.data {
            ClipData::Image(i) => Some(i),
            ClipData::Text(_) => None,
        }
    }

    /// For a card: the first `max_lines` lines (each trimmed, blank ones dropped), cut at `max`
    /// characters overall.
    pub fn preview(&self, max: usize, max_lines: usize) -> String {
        let Some(t) = self.text() else {
            return String::new();
        };
        let lines: Vec<String> = t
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
        self.text()
            .map(|t| t.trim_end().lines().count().max(1))
            .unwrap_or(1)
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

#[derive(Default)]
pub struct ClipHistory {
    items: VecDeque<ClipEntry>,
    next_id: u64,
}

impl ClipHistory {
    pub fn new() -> Self {
        Self::default()
    }

    fn insert(&mut self, data: ClipData, at: DateTime<Local>) {
        self.next_id += 1;
        self.items.push_front(ClipEntry {
            id: self.next_id,
            data,
            at,
        });
        self.items.truncate(MAX_ENTRIES);
        // the oldest images go first once there are too many
        let mut imgs = 0;
        self.items.retain(|e| {
            if e.image().is_some() {
                imgs += 1;
                imgs <= MAX_IMAGES
            } else {
                true
            }
        });
    }

    fn bring_to_front(&mut self, pos: usize, at: DateTime<Local>) -> bool {
        if pos == 0 {
            return false;
        }
        if let Some(mut e) = self.items.remove(pos) {
            e.at = at;
            self.items.push_front(e);
        }
        true
    }

    /// Adds a text copy at the front; copying something already in the list moves it to the front
    /// instead of keeping two. Returns whether the list changed.
    pub fn push_text(&mut self, text: String, at: DateTime<Local>) -> bool {
        if text.trim().is_empty() {
            return false;
        }
        let text: String = if text.chars().count() > MAX_CHARS {
            text.chars().take(MAX_CHARS).collect()
        } else {
            text
        };
        if let Some(pos) = self.items.iter().position(|e| e.text() == Some(text.as_str())) {
            return self.bring_to_front(pos, at);
        }
        self.insert(ClipData::Text(text), at);
        true
    }

    /// An image with this content hash is already in the list: move it to the front (no need to
    /// decode it again). Returns whether it was found.
    pub fn touch_image(&mut self, hash: u64, at: DateTime<Local>) -> Option<bool> {
        let pos = self
            .items
            .iter()
            .position(|e| e.image().is_some_and(|i| i.hash == hash))?;
        Some(self.bring_to_front(pos, at))
    }

    pub fn push_image(&mut self, img: ClipImage, at: DateTime<Local>) -> bool {
        if let Some(changed) = self.touch_image(img.hash, at) {
            return changed;
        }
        self.insert(ClipData::Image(Arc::new(img)), at);
        true
    }

    pub fn by_id(&self, id: u64) -> Option<&ClipEntry> {
        self.items.iter().find(|e| e.id == id)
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

pub fn hash_bytes(b: &[u8]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    b.hash(&mut h);
    h.finish()
}

/// What's on the clipboard, as read on the main thread (images are decoded later, off it).
pub enum RawClip {
    Text(String),
    Image { dib: Vec<u8>, png: Option<Vec<u8>> },
}

unsafe fn global_bytes(h: HANDLE, cap: usize) -> Option<Vec<u8>> {
    let g = HGLOBAL(h.0);
    let size = GlobalSize(g);
    if size == 0 || size > cap {
        return None;
    }
    let p = GlobalLock(g) as *const u8;
    if p.is_null() {
        return None;
    }
    let v = std::slice::from_raw_parts(p, size).to_vec();
    let _ = GlobalUnlock(g);
    Some(v)
}

/// The clipboard's text or picture, unless it's neither or the app that copied it marked it
/// private. Text wins when both are offered (spreadsheet cells also come with a picture of them).
pub fn read_raw() -> Option<RawClip> {
    unsafe {
        let has_text = IsClipboardFormatAvailable(CF_UNICODETEXT).is_ok();
        let has_img = IsClipboardFormatAvailable(CF_DIB).is_ok();
        if !has_text && !has_img {
            return None;
        }
        // Password managers and the like flag their copies with these registered formats.
        let exclude = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        let viewer_ignore = RegisterClipboardFormatW(w!("Clipboard Viewer Ignore"));
        for f in [exclude, viewer_ignore] {
            if f != 0 && IsClipboardFormatAvailable(f).is_ok() {
                return None;
            }
        }
        let can_include = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        let cloud = RegisterClipboardFormatW(w!("CanUploadToCloudClipboard"));
        let png_fmt = RegisterClipboardFormatW(w!("PNG"));

        if OpenClipboard(HWND::default()).is_err() {
            return None;
        }
        // a DWORD 0 in either of these means "keep it out of clipboard history"
        let mut private = false;
        for f in [can_include, cloud] {
            if f == 0 || IsClipboardFormatAvailable(f).is_err() {
                continue;
            }
            if let Ok(h) = GetClipboardData(f) {
                if let Some(b) = global_bytes(h, 64) {
                    if b.len() >= 4 && b[..4] == [0, 0, 0, 0] {
                        private = true;
                    }
                }
            }
        }
        let mut out = None;
        if !private && has_text {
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
                        out = Some(RawClip::Text(s.replace("\r\n", "\n")));
                    }
                }
            }
        }
        if !private && out.is_none() && has_img {
            if let Some(dib) = GetClipboardData(CF_DIB)
                .ok()
                .and_then(|h| global_bytes(h, MAX_DIB_BYTES))
            {
                let png = if png_fmt != 0 && IsClipboardFormatAvailable(png_fmt).is_ok() {
                    GetClipboardData(png_fmt)
                        .ok()
                        .and_then(|h| global_bytes(h, MAX_DIB_BYTES))
                } else {
                    None
                };
                out = Some(RawClip::Image { dib, png });
            }
        }
        let _ = CloseClipboard();
        out
    }
}

/// A clipboard bitmap (and its PNG, if any) → the picture (off the main thread: a big screenshot
/// takes a moment to decode and shrink).
pub fn decode_image(dib: Vec<u8>, png: Option<Vec<u8>>, hash: u64) -> Option<ClipImage> {
    let img = decode_dynamic(&dib, png.as_deref())?;
    let (width, height) = (img.width(), img.height());
    let small = img.thumbnail(THUMB_PX, THUMB_PX);
    let thumb = BgraImage::from_dynamic(&small, None)?;
    Some(ClipImage {
        width,
        height,
        dib,
        png,
        thumb: Arc::new(thumb),
        hash,
    })
}

fn decode_dynamic(dib: &[u8], png: Option<&[u8]>) -> Option<image::DynamicImage> {
    if let Some(img) = png.and_then(|p| image::load_from_memory(p).ok()) {
        return Some(img);
    }
    let dec = image::codecs::bmp::BmpDecoder::new_without_file_header(std::io::Cursor::new(dib)).ok()?;
    let img = image::DynamicImage::from_decoder(dec).ok()?;
    // 32-bit bitmaps often carry an alpha mask that nobody filled in: all zero would mean an
    // invisible picture
    if let image::DynamicImage::ImageRgba8(mut rgba) = img {
        if rgba.pixels().all(|p| p[3] == 0) {
            for p in rgba.pixels_mut() {
                p[3] = 255;
            }
        }
        return Some(image::DynamicImage::ImageRgba8(rgba));
    }
    Some(img)
}

/// The picture as a PNG file's bytes (to drag out or keep on the Shelf).
pub fn image_png(img: &ClipImage) -> Option<Vec<u8>> {
    if let Some(p) = &img.png {
        return Some(p.clone());
    }
    let dynimg = decode_dynamic(&img.dib, None)?;
    let mut out = std::io::Cursor::new(Vec::new());
    dynimg.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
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

/// Puts a history entry back on the clipboard, as it was copied.
pub fn write(data: &ClipData) {
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        match data {
            ClipData::Text(t) => {
                let wide: Vec<u8> = t
                    .replace('\n', "\r\n")
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .flat_map(|u| u.to_le_bytes())
                    .collect();
                set_global(CF_UNICODETEXT, &wide);
            }
            ClipData::Image(img) => {
                set_global(CF_DIB, &img.dib);
                if let Some(p) = &img.png {
                    let png_fmt = RegisterClipboardFormatW(w!("PNG"));
                    if png_fmt != 0 {
                        set_global(png_fmt, p);
                    }
                }
            }
        }
        let _ = CloseClipboard();
    }
}

/// Ctrl+V into whatever window has focus (the app the island was opened over, once it has handed
/// focus back to it).
pub fn send_paste() {
    use std::mem::size_of;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        VIRTUAL_KEY, VK_CONTROL,
    };
    let key = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let v = VIRTUAL_KEY(0x56);
    let seq = [
        key(VK_CONTROL, false),
        key(v, false),
        key(v, true),
        key(VK_CONTROL, true),
    ];
    unsafe {
        let _ = SendInput(&seq, size_of::<INPUT>() as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(min: i64) -> DateTime<Local> {
        Local::now() - chrono::Duration::minutes(min)
    }

    fn texts(h: &ClipHistory) -> Vec<String> {
        h.iter().filter_map(|e| e.text().map(str::to_string)).collect()
    }

    fn img(hash: u64) -> ClipImage {
        ClipImage {
            width: 1,
            height: 1,
            dib: vec![],
            png: None,
            thumb: Arc::new(BgraImage { width: 1, height: 1, data: vec![0; 4] }),
            hash,
        }
    }

    #[test]
    fn recopying_moves_to_front_without_duplicates() {
        let mut h = ClipHistory::new();
        assert!(h.push_text("one".into(), t(3)));
        assert!(h.push_text("two".into(), t(2)));
        assert!(!h.push_text("two".into(), t(1)), "same as the newest: no change");
        let id_one = h.iter().nth(1).unwrap().id;
        assert!(h.push_text("one".into(), t(0)));
        assert_eq!(texts(&h), ["one", "two"]);
        assert_eq!(h.iter().next().unwrap().id, id_one, "moving keeps the id");
        assert!(!h.push_text("   \n ".into(), t(0)));
    }

    #[test]
    fn keeps_only_the_newest_and_few_images() {
        let mut h = ClipHistory::new();
        for i in 0..(MAX_ENTRIES + 5) {
            h.push_text(format!("clip {i}"), t(0));
        }
        assert_eq!(h.len(), MAX_ENTRIES);
        assert_eq!(texts(&h)[0], format!("clip {}", MAX_ENTRIES + 4));
        for i in 0..(MAX_IMAGES as u64 + 3) {
            assert!(h.push_image(img(i), t(0)));
        }
        assert_eq!(h.iter().filter(|e| e.image().is_some()).count(), MAX_IMAGES);
        // the same picture again only moves it
        let n = h.len();
        assert_eq!(h.touch_image(5, t(0)), Some(true));
        assert_eq!(h.len(), n);
        assert_eq!(h.touch_image(999, t(0)), None);
    }

    #[test]
    fn remove_by_id() {
        let mut h = ClipHistory::new();
        h.push_text("a".into(), t(1));
        h.push_text("b".into(), t(0));
        let id_a = h.iter().find(|e| e.text() == Some("a")).unwrap().id;
        assert!(h.remove_id(id_a));
        assert!(!h.remove_id(id_a));
        assert_eq!(texts(&h), ["b"]);
    }

    #[test]
    fn preview_keeps_a_few_lines() {
        let e = ClipEntry {
            id: 1,
            data: ClipData::Text("a\n\n  b\tc\nd\ne".into()),
            at: t(0),
        };
        assert_eq!(e.preview(100, 3), "a\nb c\nd");
        assert_eq!(e.line_count(), 5);
        assert_eq!(e.preview(3, 3), "a\nb…");
    }

    #[test]
    fn decodes_a_32_bit_bitmap_with_an_empty_alpha_mask() {
        // BITMAPV5-less plain BITMAPINFOHEADER, 2×1, 32 bpp, BI_BITFIELDS with an alpha mask, alpha 0
        let mut dib = Vec::new();
        dib.extend_from_slice(&40u32.to_le_bytes()); // biSize
        dib.extend_from_slice(&2i32.to_le_bytes()); // width
        dib.extend_from_slice(&1i32.to_le_bytes()); // height
        dib.extend_from_slice(&1u16.to_le_bytes()); // planes
        dib.extend_from_slice(&32u16.to_le_bytes()); // bpp
        dib.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        dib.extend_from_slice(&[0u8; 20]);
        dib.extend_from_slice(&[0, 0, 255, 0, 0, 255, 0, 0]); // red, green (BGRA, alpha 0)
        let img = decode_image(dib, None, 7).expect("decodes");
        assert_eq!((img.width, img.height), (2, 1));
        let px = &img.thumb.data;
        assert_eq!(px[3], 255, "opaque");
        assert_eq!(&px[0..3], &[0, 0, 255], "BGRA red");
    }
}
