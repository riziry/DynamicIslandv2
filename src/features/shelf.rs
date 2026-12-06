//! The Shelf: files kept for later (the list itself is a setting, `shelf_items`, so it survives
//! restarts), the file part of its slice (cached: thumbnails are slow), and the clipboard history
//! shown in its second tab.
//!
//! Owns the cached file part.

use crate::clipboard::{ClipEntry, ClipHistory};
use crate::gfx::{file_icon, shell_thumb};
use crate::physics::fmt_bytes;
use crate::qt;
use crate::store::AppSettings;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;

pub struct Shelf {
    files: Value,
}

/// "Long file name.txt" → "Long…me.txt" (at most `max_chars`).
pub fn middle_trim(s: &str, max_chars: usize) -> String {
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

/// Adds files / folders that exist and aren't on the shelf yet, up to `cap` items.
pub fn add_paths(items: &mut Vec<String>, paths: &[String], cap: usize) {
    for raw in paths {
        if items.len() >= cap {
            break;
        }
        let p = Path::new(raw);
        if !(p.is_file() || p.is_dir()) {
            continue;
        }
        if !items.iter().any(|ex| ex.eq_ignore_ascii_case(raw)) {
            items.push(raw.clone());
        }
    }
}

/// Writes a clipboard-history entry to "Clipboard 2026-12-05 19.42.07.txt" in `dir`, for the Shelf
/// or a drag-out. Returns its path. Never for a password: those stay off the disk.
pub fn clip_to_file(e: &ClipEntry, dir: &Path) -> Option<String> {
    if e.secret {
        return None;
    }
    let bytes = e.text.replace('\n', "\r\n").into_bytes();
    std::fs::create_dir_all(dir).ok()?;
    let stem = format!("Clipboard {}", e.at.format("%Y-%m-%d %H.%M.%S"));
    let mut path = dir.join(format!("{}.txt", stem));
    let mut n = 2;
    while path.exists() {
        // the same clip saved before: reuse it if it's identical
        if std::fs::read(&path).ok().as_deref() == Some(bytes.as_slice()) {
            return Some(path.to_string_lossy().into_owned());
        }
        path = dir.join(format!("{} ({}).txt", stem, n));
        n += 1;
    }
    std::fs::write(&path, &bytes).ok()?;
    Some(path.to_string_lossy().into_owned())
}

impl Shelf {
    pub fn new() -> Self {
        Self { files: json!({}) }
    }

    /// Rebuilds the file part: drops items that no longer exist (from `items`), sizes, and
    /// thumbnails (slow: only when the files change).
    pub fn rebuild(&mut self, items: &mut Vec<String>) {
        items.retain(|p| {
            let pt = Path::new(p);
            pt.is_file() || pt.is_dir()
        });
        let mut total_bytes = 0u64;
        let mut folders = 0usize;
        let mut rows = Vec::new();
        for (idx, path_str) in items.iter().enumerate() {
            let p = Path::new(path_str);
            let is_dir = p.is_dir();
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or(path_str).to_string();
            let ext = if is_dir {
                String::new()
            } else {
                p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_uppercase())
                    .unwrap_or_default()
            };
            let size_lbl = if is_dir {
                folders += 1;
                "Folder".to_string()
            } else {
                let sz = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                total_bytes += sz;
                fmt_bytes(sz as f64)
            };
            let img_key = format!("shelf/{}", idx);
            if let Some(img) = shell_thumb(path_str, 96).or_else(|| file_icon(p)) {
                qt::set_image(img_key.clone(), Arc::new(img));
            }
            let has_img = qt::has_image(&img_key);
            rows.push(json!({
                "idx": idx,
                "path": path_str,
                "name": middle_trim(&name, 13),
                "fullName": name,
                "ext": ext,
                "isDir": is_dir,
                "sizeText": size_lbl,
                "iconUrl": if has_img { format!("image://flux/{}?n={}", img_key, items.len()) } else { String::new() },
            }));
        }
        let n = rows.len();
        let header = if n == 0 {
            "Shelf".to_string()
        } else {
            format!("Shelf · {} item{}", n, if n == 1 { "" } else { "s" })
        };
        let sub = if n == 0 {
            "Empty".to_string()
        } else if folders > 0 && total_bytes > 0 {
            format!(
                "{} · {} folder{}",
                fmt_bytes(total_bytes as f64),
                folders,
                if folders == 1 { "" } else { "s" }
            )
        } else if folders > 0 {
            format!("{} folder{}", folders, if folders == 1 { "" } else { "s" })
        } else {
            fmt_bytes(total_bytes as f64)
        };
        self.files = json!({ "items": rows, "count": n, "header": header, "sub": sub });
    }

    /// The Shelf slice: the cached file part plus the clipboard history. Cheap (no thumbnails), so
    /// every copy can re-send it.
    pub fn slice(&self, s: &AppSettings, clips: &ClipHistory) -> Value {
        let now_l = chrono::Local::now();
        let on = s.clip_history;
        let clip_rows: Vec<Value> = if on {
            clips
                .iter()
                .map(|e| {
                    let lines = e.line_count();
                    json!({
                        "key": format!("c{}", e.id),
                        "id": e.id,
                        // a hidden secret's text never leaves Rust: dots until revealed
                        "text": e.preview(220, 7),
                        "secret": e.secret,
                        "revealed": e.revealed,
                        "info": if lines > 1 && (!e.secret || e.revealed) {
                            format!("{} lines", lines)
                        } else if e.secret {
                            "Password".to_string()
                        } else {
                            String::new()
                        },
                        "ago": e.ago(now_l),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let mut v = self.files.clone();
        if let Some(o) = v.as_object_mut() {
            o.insert("dragMode".into(), json!(s.shelf_drag_mode));
            o.insert("keepAfterDrag".into(), json!(s.shelf_keep_after_drag));
            o.insert("max".into(), json!(s.shelf_max));
            o.insert("clipOn".into(), json!(on));
            o.insert("clipCount".into(), json!(clip_rows.len()));
            o.insert("clips".into(), json!(clip_rows));
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn middle_trim_keeps_both_ends() {
        assert_eq!(middle_trim("short.txt", 13), "short.txt");
        assert_eq!(middle_trim("a_very_long_name.txt", 13), "a_very…me.txt");
    }
}
