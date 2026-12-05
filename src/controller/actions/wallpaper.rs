//! Wallpaper picker: local folder and online providers.

use super::*;
use crate::dragdrop::pick_folder_dialog;
use crate::launcher::{apply_wallpaper_async, purity_bits, shell_open};
use std::path::{Path, PathBuf};

impl AppController {
    pub(super) fn act_wallpaper(&mut self, action: &str, payload: Value) {
        match action {
            "wall:setTab" => {
                self.walls.set_tab(&val_str(&payload));
                if self.walls.online_tab() && self.walls.online_stale(&self.store.s.online_provider) {
                    self.load_online_wallpapers(true);
                } else if !self.walls.online_tab() && self.walls.local_empty() {
                    self.walls.refresh_local(&self.store.s.wallpaper_dir, &self.sink);
                }
                self.push_wallpapers();
            }
            "wall:cycleFit" => {
                self.store.s.wallpaper_fit = (self.store.s.wallpaper_fit + 1) % 4;
                self.store.save_settings();
                let cur = self.walls.current_path().to_string();
                if !cur.is_empty() && Path::new(&cur).is_file() {
                    apply_wallpaper_async(cur, self.store.s.wallpaper_fit, false, self.sink.clone());
                }
                self.push_wallpapers();
                self.push_settings();
            }
            "wall:shuffleLocal" => {
                if let Some(pick) = self.walls.shuffle_pick() {
                    apply_wallpaper_async(pick, self.store.s.wallpaper_fit, true, self.sink.clone());
                }
            }
            "wall:openFolder" => {
                let dir = &self.store.s.wallpaper_dir;
                let _ = std::fs::create_dir_all(dir);
                shell_open(dir);
            }
            "wall:browseFolder" => {
                let owner = self.shell.aux_hwnds.get("settings").copied().unwrap_or(self.shell.island_hwnd);
                if let Some(chosen) = pick_folder_dialog(owner, &self.store.s.wallpaper_dir) {
                    self.store.s.wallpaper_dir = chosen;
                    self.store.save_settings();
                    self.walls.refresh_local(&self.store.s.wallpaper_dir, &self.sink);
                    self.push_wallpapers();
                    self.push_settings();
                }
            }
            "wall:applyLocal" => {
                let path = payload
                    .get("path")
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| val_str(&payload));
                let close = payload.get("close").and_then(|v| v.as_bool()).unwrap_or(false);
                if !path.is_empty() {
                    apply_wallpaper_async(path, self.store.s.wallpaper_fit, close, self.sink.clone());
                    if close {
                        self.collapse();
                    }
                }
            }
            "wall:setProvider" => {
                let p = val_str(&payload);
                if ["wallhaven", "konachan", "picsum", "bing"].contains(&p.as_str()) {
                    self.store.s.online_provider = p;
                    self.store.s.online_sort = 0;
                    self.walls.clear_query();
                    self.store.save_settings();
                    self.load_online_wallpapers(true);
                }
            }
            "wall:setSort" => {
                self.store.s.online_sort = val_i64(&payload, 0) as i32;
                self.store.save_settings();
                self.load_online_wallpapers(true);
            }
            "wall:search" => {
                self.walls.set_query(val_str(&payload));
                self.load_online_wallpapers(true);
            }
            "wall:toggleCat" => {
                let bit = val_i64(&payload, 0) as usize;
                let s = &mut self.store.s;
                let cur = if s.wallhaven_categories.len() == 3 { s.wallhaven_categories.clone() } else { "111".into() };
                if let Some(next) = flip_bit(&cur, bit) {
                    s.wallhaven_categories = next;
                    self.online_filters_changed();
                }
            }
            "wall:togglePurity" => {
                let bit = val_i64(&payload, 0) as usize;
                if let Some(next) = flip_bit(&purity_bits(&self.store.s), bit) {
                    self.store.s.wallhaven_purity_bits = next;
                    self.online_filters_changed();
                }
            }
            "wall:loadMore" => {
                if self.walls.can_load_more() {
                    self.load_online_wallpapers(false);
                }
            }
            "wall:retryOnline" => self.load_online_wallpapers(true),
            "wall:downloadOnline" => {
                let idx = payload
                    .get("idx")
                    .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)))
                    .unwrap_or(0) as usize;
                let apply = payload.get("apply").and_then(|v| v.as_bool()).unwrap_or(true);
                let dir = PathBuf::from(&self.store.s.wallpaper_dir);
                if self.walls.start_download(idx, dir, apply, &self.sink) {
                    self.push_wallpapers();
                }
            }
            "wall:openPage" => {
                let u = val_str(&payload);
                if !u.is_empty() {
                    shell_open(&u);
                }
            }
            _ => {}
        }
    }

    /// Loads the online list (first page with `reset`, else the next one) and re-publishes.
    pub(crate) fn load_online_wallpapers(&mut self, reset: bool) {
        if self.walls.load_online(reset, &self.store.s, &self.sink) {
            self.push_wallpapers();
        }
    }

    /// The online filters changed: the list starts over (reloaded if it's on screen).
    pub(crate) fn invalidate_online_wallpapers(&mut self) {
        self.walls.reset_online();
        if self.shell.overlay == "wallpaper" && self.walls.online_tab() {
            self.load_online_wallpapers(true);
        } else {
            self.push_wallpapers();
        }
    }

    /// A Wallhaven category / purity was flipped in the picker (saved; reloaded if on screen).
    fn online_filters_changed(&mut self) {
        self.store.save_settings();
        if self.shell.overlay == "wallpaper" && self.walls.online_tab() {
            self.load_online_wallpapers(true);
        } else {
            self.push_wallpapers();
        }
        self.push_settings();
    }
}

/// "101" with bit `bit` flipped; None when it's out of range or would turn every bit off.
fn flip_bit(bits: &str, bit: usize) -> Option<String> {
    let mut chars: Vec<char> = bits.chars().collect();
    if bit >= 3 || chars.len() != 3 {
        return None;
    }
    chars[bit] = if chars[bit] == '1' { '0' } else { '1' };
    chars.contains(&'1').then(|| chars.into_iter().collect())
}
