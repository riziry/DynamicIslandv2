//! Page carousel, Home shortcuts and the tray menu.

use super::*;

impl AppController {
    pub(super) fn act_pages(&mut self, action: &str, payload: Value) {
        match action {
            "page:go" => {
                let target = val_str(&payload);
                if ALL_PAGES.contains(&target.as_str()) {
                    self.expand(Some(&target), true);
                }
            }
            "page:index" => {
                let idx = val_i64(&payload, -1) as usize;
                if let Some(k) = self.ordered_pages(false).get(idx).cloned() {
                    self.expand(Some(&k), true);
                }
            }
            "page:step" => {
                let mut delta = val_i64(&payload, 0) as isize;
                let from_swipe = payload.get("swipe").and_then(|v| v.as_bool()).unwrap_or(false);
                if from_swipe && self.store.s.invert_swipe {
                    delta = -delta;
                }
                self.step_page(delta);
            }
            "home:tile" => {
                let id = val_str(&payload);
                match id.as_str() {
                    "search" => self.open_overlay("launcher"),
                    "walls" => self.open_overlay("wallpaper"),
                    "caffeine" => self.set_caffeine(!self.toggles.caffeine()),
                    "settings" => {
                        self.collapse();
                        self.open_settings(None);
                    }
                    other if ALL_PAGES.contains(&other) => self.expand(Some(other), true),
                    // one of your commands as a tile
                    other => {
                        if self.store.s.commands.contains_key(other) {
                            self.collapse();
                            self.run_user_command(other);
                        }
                    }
                }
            }
            "tray:open" => {
                if self.shell.expanded {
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
                let on = val_bool(&payload, !self.toggles.caffeine());
                self.set_caffeine(on);
            }
            "tray:quit" => self.quit(),
            _ => {}
        }
    }

    /// The next / previous page (wheel, swipe, arrows); wraps around with "loop pages" on. On the
    /// closed island it just opens.
    fn step_page(&mut self, delta: isize) {
        if !self.shell.expanded {
            self.expand(None, false);
            return;
        }
        let pages = self.ordered_pages(false);
        if pages.len() <= 1 || delta == 0 {
            return;
        }
        let cur_idx = pages.iter().position(|p| p == &self.shell.page).unwrap_or(0) as isize;
        let n = pages.len() as isize;
        let next_idx = if self.store.s.loop_pages {
            ((cur_idx + delta) % n + n) % n
        } else {
            (cur_idx + delta).clamp(0, n - 1)
        } as usize;
        if next_idx != cur_idx as usize {
            let target = pages[next_idx].clone();
            if self.shell.transient_page.as_deref() != Some(target.as_str()) {
                self.shell.transient_page = None;
            }
            self.expand(Some(&target), true);
        }
    }
}
