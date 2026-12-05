//! Shelf page: files, drag out, and clipboard history.

use super::*;
use crate::app_info::data_dir;
use crate::dragdrop::start_shelf_drag_out;
use crate::features::clipboard::recopied_toast;
use crate::features::shelf::{add_paths, clip_to_file};
use crate::launcher::shell_open;
use std::process::Command;

impl AppController {
    pub(super) fn act_shelf(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            "shelf:setMode" => {
                let m = val_str(&payload);
                self.store.s.shelf_drag_mode = if m == "move" { "move".into() } else { "copy".into() };
                self.store.save_settings();
                self.push_shelf();
                self.push_settings();
            }
            "shelf:toggleKeep" => {
                self.store.s.shelf_keep_after_drag = !self.store.s.shelf_keep_after_drag;
                self.store.save_settings();
                self.push_shelf();
                self.push_settings();
            }
            "shelf:copyPaths" => {
                let joined = self.store.s.shelf_items.join("\r\n");
                if !joined.is_empty() {
                    self.clip.suppress(now, 1200);
                    copy_utf16_clipboard(&joined);
                }
            }
            "shelf:clear" => self.clear_shelf(),
            "shelf:remove" => {
                let idx = val_i64(&payload, -1) as usize;
                if idx < self.store.s.shelf_items.len() {
                    self.store.s.shelf_items.remove(idx);
                    self.shelf_changed();
                }
            }
            "shelf:open" => {
                if let Some(p) = self.store.s.shelf_items.get(val_i64(&payload, -1) as usize) {
                    shell_open(p);
                }
            }
            "shelf:reveal" => {
                if let Some(p) = self.store.s.shelf_items.get(val_i64(&payload, -1) as usize) {
                    let _ = Command::new("explorer.exe").arg(format!("/select,{}", p)).spawn();
                }
            }
            "shelf:dragOut" => {
                let idx = val_i64(&payload, -1);
                let items = &self.store.s.shelf_items;
                let files: Vec<String> = if idx < 0 {
                    items.clone()
                } else {
                    items.get(idx as usize).cloned().into_iter().collect()
                };
                if files.is_empty() {
                    return;
                }
                let dropped = start_shelf_drag_out(&files, self.store.s.shelf_drag_mode == "move");
                if dropped && !self.store.s.shelf_keep_after_drag {
                    self.store.s.shelf_items.retain(|x| !files.contains(x));
                    self.shelf_changed();
                }
            }

            // Clipboard history (Shelf page). Entries are addressed by id: indices shift with
            // every copy.
            "clip:copy" => self.copy_clip(val_i64(&payload, -1) as u64),
            // a password's eye: show / hide it (all hidden again when the island closes)
            "clip:reveal" => {
                if self.clip.history_mut().toggle_reveal(val_i64(&payload, -1) as u64) {
                    self.publish_shelf();
                }
            }
            "clip:remove" => {
                if self.clip.history_mut().remove_id(val_i64(&payload, -1) as u64) {
                    self.publish_shelf();
                }
            }
            "clip:clear" => {
                self.clip.history_mut().clear();
                self.publish_shelf();
            }
            // keep it: a .txt file on the Shelf (saved in the data folder). Never a password.
            "clip:toShelf" => {
                let id = val_i64(&payload, -1) as u64;
                if self.store.s.shelf_items.len() >= self.store.s.shelf_max.max(1) as usize {
                    return;
                }
                let dir = data_dir().join("Shelf clips");
                if let Some(path) = self.clip.history().by_id(id).and_then(|e| clip_to_file(e, &dir)) {
                    if !self.store.s.shelf_items.contains(&path) {
                        self.store.s.shelf_items.push(path);
                        self.store.save_settings();
                    }
                    self.push_shelf();
                    self.push_island();
                }
            }
            // drag a clip out as a .txt file into any app or folder. Never a password.
            "clip:dragOut" => {
                let id = val_i64(&payload, -1) as u64;
                let dir = std::env::temp_dir().join("DynamicIsland clips");
                if let Some(path) = self.clip.history().by_id(id).and_then(|e| clip_to_file(e, &dir)) {
                    start_shelf_drag_out(&[path], false);
                }
            }
            _ => {}
        }
    }

    /// The shelf's list changed: save it and re-publish (the pill shows a count).
    fn shelf_changed(&mut self) {
        self.store.save_settings();
        self.push_shelf();
        self.push_island();
    }

    pub(super) fn clear_shelf(&mut self) {
        self.store.s.shelf_items.clear();
        self.shelf_changed();
    }

    /// Copies a history entry again; the user pastes it where they like. The island closes, which
    /// hands focus back to the app it was opened over (so Ctrl+V works right away), and says what
    /// was copied (dots for a password).
    pub fn copy_clip(&mut self, id: u64) {
        let Some(e) = self.clip.history().by_id(id) else {
            return;
        };
        let (text, secret) = (e.text.clone(), e.secret);
        // our own write: no second "Copied" note from the clipboard listener
        self.clip.suppress(Instant::now(), 1200);
        crate::clipboard::write(&text, secret);
        // it's the newest copy now
        if self.clip.history_mut().push(text.clone(), secret, chrono::Local::now()) {
            self.publish_shelf();
        }
        self.collapse();
        let toast = recopied_toast(&text, secret, self.accent());
        self.post_toast(toast);
    }

    /// Files dropped on the island or sent with `--ipc shelf`.
    pub fn add_shelf_paths(&mut self, paths: &[String]) {
        let cap = self.store.s.shelf_max.max(1) as usize;
        add_paths(&mut self.store.s.shelf_items, paths, cap);
        self.shelf_changed();
    }
}
