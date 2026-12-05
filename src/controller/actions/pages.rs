//! Page carousel, Home shortcuts and the tray menu.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn act_pages(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            // ================================================================
            // Page Carousel & Home Shortcuts & Tray
            // ================================================================
            "page:go" => {
                let target = val_str(&payload);
                if ALL_PAGES.contains(&target.as_str()) {
                    self.expand(Some(&target), true);
                }
            }
            "page:index" => {
                let idx = val_i64(&payload, -1) as usize;
                let pages = self.ordered_pages(false);
                if let Some(k) = pages.get(idx).cloned() {
                    self.expand(Some(&k), true);
                }
            }
            "page:step" => {
                let mut delta = val_i64(&payload, 0) as isize;
                let from_swipe = payload
                    .get("swipe")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if from_swipe && self.store.s.invert_swipe {
                    delta = -delta;
                }
                if !self.expanded {
                    self.expand(None, false);
                    return;
                }
                let pages = self.ordered_pages(false);
                if pages.len() <= 1 || delta == 0 {
                    return;
                }
                let cur_idx = pages
                    .iter()
                    .position(|p| p == &self.current_page)
                    .unwrap_or(0) as isize;
                let n = pages.len() as isize;
                let next_idx = if self.store.s.loop_pages {
                    ((cur_idx + delta) % n + n) % n
                } else {
                    (cur_idx + delta).clamp(0, n - 1)
                } as usize;
                if next_idx != cur_idx as usize {
                    let target = pages[next_idx].clone();
                    if self.transient_page.as_deref() != Some(target.as_str()) {
                        self.transient_page = None;
                    }
                    self.expand(Some(&target), true);
                }
            }
            "home:tile" => {
                let id = val_str(&payload);
                match id.as_str() {
                    "search" => self.open_overlay("launcher"),
                    "walls" => self.open_overlay("wallpaper"),
                    "caffeine" => self.set_caffeine(!self.caffeine),
                    "settings" => {
                        self.collapse();
                        self.open_settings(None);
                    }
                    other if ALL_PAGES.contains(&other) => self.expand(Some(other), true),
                    _ => {}
                }
            }
            "tray:open" => {
                if self.expanded {
                    self.collapse();
                } else {
                    self.expand(None, true);
                }
            }
            "tray:launcher" => self.open_overlay("launcher"),
            "tray:wallpapers" => self.open_overlay("wallpaper"),
            "tray:settings" => self.open_settings(None),
            "tray:wizard" => self.open_wizard(0),
            "tray:dnd" => {
                let on = val_bool(&payload, !self.store.s.do_not_disturb);
                self.set_do_not_disturb(on);
            }
            "tray:caffeine" => {
                let on = val_bool(&payload, !self.caffeine);
                self.set_caffeine(on);
            }
            "tray:quit" => {
                self.store.save_settings();
                self.store.save_todos();
                qt::quit_app();
            }

            _ => {}
        }
    }
}
