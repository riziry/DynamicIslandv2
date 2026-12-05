//! Wallpaper picker: local folder and online providers.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn act_wallpaper(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            // ================================================================
            // Wallpapers
            // ================================================================
            "wall:setTab" => {
                let tab = val_str(&payload);
                self.wall.tab = if tab == "online" {
                    "online".into()
                } else {
                    "local".into()
                };
                let prov_mismatch = self
                    .wall
                    .online_items
                    .first()
                    .map(|w| w.provider.as_str() != self.store.s.online_provider.as_str())
                    .unwrap_or(false);
                if self.wall.tab == "online" && (self.wall.online_items.is_empty() || prov_mismatch)
                {
                    self.load_online_wallpapers(true);
                } else if self.wall.tab == "local" && self.wall.local_files.is_empty() {
                    self.refresh_local_wallpapers();
                }
                self.push_wallpapers();
            }
            "wall:cycleFit" => {
                self.store.s.wallpaper_fit = (self.store.s.wallpaper_fit + 1) % 4;
                self.store.save_settings();
                if !self.wall.current_path.is_empty() && Path::new(&self.wall.current_path).is_file()
                {
                    apply_wallpaper_async(
                        self.wall.current_path.clone(),
                        self.store.s.wallpaper_fit,
                        false,
                        self.sink.clone(),
                    );
                }
                self.push_wallpapers();
                self.push_settings();
            }
            "wall:shuffleLocal" => {
                let candidates: Vec<String> = self
                    .wall
                    .local_files
                    .iter()
                    .filter(|p| !p.eq_ignore_ascii_case(&self.wall.current_path))
                    .cloned()
                    .collect();
                if let Some(pick) = candidates.choose(&mut rand::thread_rng()).cloned() {
                    apply_wallpaper_async(
                        pick,
                        self.store.s.wallpaper_fit,
                        true,
                        self.sink.clone(),
                    );
                }
            }
            "wall:openFolder" => {
                let dir = &self.store.s.wallpaper_dir;
                let _ = std::fs::create_dir_all(dir);
                shell_open(dir);
            }
            "wall:browseFolder" => {
                let owner = self
                    .aux_hwnds
                    .get("settings")
                    .copied()
                    .unwrap_or(self.island_hwnd);
                if let Some(chosen) = pick_folder_dialog(owner, &self.store.s.wallpaper_dir) {
                    self.store.s.wallpaper_dir = chosen;
                    self.store.save_settings();
                    self.refresh_local_wallpapers();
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
                let close = payload
                    .get("close")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if !path.is_empty() {
                    apply_wallpaper_async(
                        path,
                        self.store.s.wallpaper_fit,
                        close,
                        self.sink.clone(),
                    );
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
                    self.wall.online_query.clear();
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
                self.wall.online_query = val_str(&payload);
                self.load_online_wallpapers(true);
            }
            "wall:toggleCat" => {
                let bit = val_i64(&payload, 0) as usize;
                let mut chars: Vec<char> = if self.store.s.wallhaven_categories.len() == 3 {
                    self.store.s.wallhaven_categories.chars().collect()
                } else {
                    vec!['1', '1', '1']
                };
                if bit < 3 {
                    chars[bit] = if chars[bit] == '1' { '0' } else { '1' };
                    if chars.contains(&'1') {
                        self.store.s.wallhaven_categories = chars.into_iter().collect();
                        self.store.save_settings();
                        if self.overlay == "wallpaper" && self.wall.tab == "online" {
                            self.load_online_wallpapers(true);
                        } else {
                            self.push_wallpapers();
                        }
                        self.push_settings();
                    }
                }
            }
            "wall:togglePurity" => {
                let bit = val_i64(&payload, 0) as usize;
                let mut chars: Vec<char> = purity_bits(&self.store.s).chars().collect();
                if bit < 3 && chars.len() == 3 {
                    chars[bit] = if chars[bit] == '1' { '0' } else { '1' };
                    if chars.contains(&'1') {
                        self.store.s.wallhaven_purity_bits = chars.into_iter().collect();
                        self.store.save_settings();
                        if self.overlay == "wallpaper" && self.wall.tab == "online" {
                            self.load_online_wallpapers(true);
                        } else {
                            self.push_wallpapers();
                        }
                        self.push_settings();
                    }
                }
            }
            "wall:loadMore" => {
                if self.wall.online_has_more && !self.wall.online_loading {
                    self.load_online_wallpapers(false);
                }
            }
            "wall:retryOnline" => {
                self.load_online_wallpapers(true);
            }
            "wall:downloadOnline" => {
                let idx = payload
                    .get("idx")
                    .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)))
                    .unwrap_or(0) as usize;
                let apply = payload
                    .get("apply")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let Some(item) = self.wall.online_items.get(idx).cloned() else {
                    return;
                };
                let dl_key = format!("{}:{}", item.provider, item.id);
                if self.wall.download_prog.contains_key(&dl_key) {
                    return;
                }
                self.wall.download_prog.insert(dl_key, 0.01);
                self.push_wallpapers();

                let dir = PathBuf::from(&self.store.s.wallpaper_dir);
                let sink = self.sink.clone();
                let prov = item.provider.clone();
                let id = item.id.clone();
                thread::spawn(move || {
                    let sink_p = sink.clone();
                    let prov_p = prov.clone();
                    let id_p = id.clone();
                    let res = download_online_wall(&item, &dir, move |frac| {
                        sink_p.send(AppEvent::OnlineWallDownloadProgress {
                            provider: prov_p.clone(),
                            id: id_p.clone(),
                            frac,
                        });
                    });
                    sink.send(AppEvent::OnlineWallDownloaded {
                        provider: prov,
                        id,
                        apply,
                        result: res,
                    });
                });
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
}
