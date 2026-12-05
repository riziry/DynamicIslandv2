//! Shelf page: files, drag out, and clipboard history.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn act_shelf(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            // ================================================================
            // Shelf
            // ================================================================
            "shelf:setMode" => {
                let m = val_str(&payload);
                self.store.s.shelf_drag_mode = if m == "move" {
                    "move".into()
                } else {
                    "copy".into()
                };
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
                    self.suppress_clip_until = now + Duration::from_millis(1200);
                    copy_utf16_clipboard(&joined);
                }
            }
            "shelf:clear" => {
                self.store.s.shelf_items.clear();
                self.store.save_settings();
                self.push_shelf();
                self.push_island();
            }
            "shelf:remove" => {
                let idx = val_i64(&payload, -1) as usize;
                if idx < self.store.s.shelf_items.len() {
                    self.store.s.shelf_items.remove(idx);
                    self.store.save_settings();
                    self.push_shelf();
                    self.push_island();
                }
            }
            "shelf:open" => {
                let idx = val_i64(&payload, -1) as usize;
                if let Some(p) = self.store.s.shelf_items.get(idx) {
                    shell_open(p);
                }
            }
            "shelf:reveal" => {
                let idx = val_i64(&payload, -1) as usize;
                if let Some(p) = self.store.s.shelf_items.get(idx) {
                    let _ = Command::new("explorer.exe")
                        .arg(format!("/select,{}", p))
                        .spawn();
                }
            }
            "shelf:dragOut" => {
                let idx = val_i64(&payload, -1);
                let files: Vec<String> = if idx < 0 {
                    self.store.s.shelf_items.clone()
                } else if let Some(p) = self.store.s.shelf_items.get(idx as usize) {
                    vec![p.clone()]
                } else {
                    Vec::new()
                };
                if files.is_empty() {
                    return;
                }
                let move_mode = self.store.s.shelf_drag_mode == "move";
                let dropped = start_shelf_drag_out(&files, move_mode);
                if dropped && !self.store.s.shelf_keep_after_drag {
                    self.store.s.shelf_items.retain(|x| !files.contains(x));
                    self.store.save_settings();
                    self.push_shelf();
                    self.push_island();
                }
            }

            // Clipboard history (launcher): paste an entry, forget one, forget all
            // Clipboard history (Shelf page). Entries are addressed by id: indices shift with
            // every copy.
            "clip:copy" => {
                let id = val_i64(&payload, -1) as u64;
                self.copy_clip(id);
            }
            // a password's eye: show / hide it (all hidden again when the island closes)
            "clip:reveal" => {
                let id = val_i64(&payload, -1) as u64;
                if self.clips.toggle_reveal(id) {
                    self.publish_shelf();
                }
            }
            "clip:remove" => {
                let id = val_i64(&payload, -1) as u64;
                if self.clips.remove_id(id) {
                    self.publish_shelf();
                }
            }
            "clip:clear" => {
                self.clips.clear();
                self.publish_shelf();
            }
            // keep it: a .txt file on the Shelf (saved in the data folder). Never a password.
            "clip:toShelf" => {
                let id = val_i64(&payload, -1) as u64;
                let max = self.store.s.shelf_max.max(1) as usize;
                if self.store.s.shelf_items.len() >= max {
                    return;
                }
                let dir = data_dir().join("Shelf clips");
                if let Some(path) = self.clips.by_id(id).and_then(|e| clip_to_file(e, &dir)) {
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
                if let Some(path) = self.clips.by_id(id).and_then(|e| clip_to_file(e, &dir)) {
                    start_shelf_drag_out(&[path], false);
                }
            }
            _ => {}
        }
    }

    /// Copies a history entry again; the user pastes it where they like. The island closes, which
    /// hands focus back to the app it was opened over (so Ctrl+V works right away), and says what
    /// was copied (dots for a password).
    pub fn copy_clip(&mut self, id: u64) {
        let Some(e) = self.clips.by_id(id) else {
            return;
        };
        let (text, secret) = (e.text.clone(), e.secret);
        // our own write: no second "Copied" note from the clipboard listener
        self.suppress_clip_until = Instant::now() + Duration::from_millis(1200);
        crate::clipboard::write(&text, secret);
        // it's the newest copy now
        if self.clips.push(text.clone(), secret, chrono::Local::now()) {
            self.publish_shelf();
        }
        self.collapse();
        let acc = self.tokens().accent.to_qml();
        self.post_toast(ToastEvent {
            key: "clip".into(),
            kind: "system".into(),
            priority: PRI_NOTIFICATION,
            queueable: false,
            duration_ms: 1800,
            glyph: "\u{E8C8}".into(),
            accent: acc,
            title: if secret { "Password copied".into() } else { "Copied from history".into() },
            subtitle: if secret {
                format!("{}  ·  hidden", crate::clipboard::MASK)
            } else {
                crate::clipboard::summary(&text, false, 48)
            },
            body: String::new(),
            app_name: String::new(),
            value: 0.0,
            value_text: String::new(),
            interactive_slider: String::new(),
            icon_url: String::new(),
            count: 1,
            started_at: Instant::now(),
            remain_ms: 1800,
            click_action: ToastAction::None,
        });
    }

    pub fn add_shelf_paths(&mut self, paths: &[String]) {
        let cap = self.store.s.shelf_max.max(1) as usize;
        for raw in paths {
            if self.store.s.shelf_items.len() >= cap {
                break;
            }
            let p = Path::new(raw);
            if !(p.is_file() || p.is_dir()) {
                continue;
            }
            if !self
                .store
                .s
                .shelf_items
                .iter()
                .any(|ex| ex.eq_ignore_ascii_case(raw))
            {
                self.store.s.shelf_items.push(raw.clone());
            }
        }
        self.store.save_settings();
        self.push_shelf();
        self.push_island();
    }

}
