//! App index (for the launcher) and wallpaper events (local thumbnails, online lists, downloads, applied).

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn on_launcher_event(&mut self, ev: AppEvent) {
        let now = Instant::now();
        match ev {
            AppEvent::AppsIndexed(list) => {
                self.apps.set_indexed(list);
                if let Some(ms) = &self.media_svc {
                    ms.update_aumid_names(self.apps.aumid_names.clone());
                }
                self.push_settings();
                if self.overlay == "launcher" {
                    self.push_launcher();
                }
            }
            AppEvent::AppIconsBatch(batch) => {
                for &(idx, ref img) in &batch {
                    qt::set_image(format!("app/{}", idx), Arc::new(img.clone()));
                }
                self.apps.apply_icon_batch(batch);
                if self.overlay == "launcher" {
                    self.push_launcher();
                }
            }
            AppEvent::WallpaperApplied {
                path,
                announce,
                thumb: _,
                seed,
            } => {
                self.wall.current_path = path.clone();
                self.wall_seed = seed;
                if self.store.s.palette == "wallpaper" {
                    self.push_theme();
                }
                if self.overlay == "wallpaper" {
                    self.push_wallpapers();
                }
                if announce {
                    let fname = Path::new(&path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Wallpaper")
                        .to_string();
                    let acc = self.tokens().accent.to_qml();
                    self.post_toast(ToastEvent {
                        key: "wall".into(),
                        kind: "system".into(),
                        priority: PRI_SYSTEM,
                        queueable: true,
                        duration_ms: 2600,
                        glyph: "\u{E91B}".into(),
                        accent: acc,
                        title: "Wallpaper applied".into(),
                        subtitle: fname,
                        body: String::new(),
                        app_name: String::new(),
                        value: 0.0,
                        value_text: String::new(),
                        interactive_slider: String::new(),
                        icon_url: String::new(),
                        count: 1,
                        started_at: now,
                        remain_ms: 2600,
                        click_action: ToastAction::None,
                    });
                }
            }
            AppEvent::LocalWallThumb { gen, idx, img } => {
                if gen == self.wall.local_gen {
                    qt::set_image(format!("wall_local/{}/{}", gen, idx), Arc::new(img));
                    if self.overlay == "wallpaper" {
                        self.push_wallpapers();
                    }
                }
            }
            AppEvent::OnlineWallsLoaded { gen, items } => {
                if gen == self.wall.online_gen {
                    self.wall.online_loading = false;
                    match items {
                        Ok((list, more)) => {
                            crate::app_info::log_trace(&format!(
                                "online_walls loaded prov={} count={} nsfw={} purity={} more={}",
                                list.first().map(|w| w.provider.as_str()).unwrap_or("-"),
                                list.len(),
                                list.iter().filter(|w| w.nsfw).count(),
                                purity_bits(&self.store.s),
                                more
                            ));
                            self.wall.online_has_more = more;
                            let queue: Arc<std::sync::Mutex<std::collections::VecDeque<(String, String, String, bool)>>> =
                                Arc::new(std::sync::Mutex::new(
                                    list.iter()
                                        .filter(|w| !qt::has_image(&format!("wall_online/{}/{}", w.provider, w.id)))
                                        .map(|w| (w.provider.clone(), w.id.clone(), w.thumb.clone(), w.nsfw))
                                        .collect(),
                                ));
                            self.wall.online_items.extend(list);

                            let workers = 6usize;
                            for _ in 0..workers {
                                let q = Arc::clone(&queue);
                                let sink = self.sink.clone();
                                thread::spawn(move || loop {
                                    let job = {
                                        let Ok(mut g) = q.lock() else { break };
                                        g.pop_front()
                                    };
                                    let Some((prov, id, url, nsfw)) = job else { break };
                                    if let Some(img) = crate::launcher::fetch_online_thumb(&url) {
                                        let blurred = if nsfw { Some(img.blurred(18)) } else { None };
                                        sink.send(AppEvent::OnlineWallThumb {
                                            gen,
                                            provider: prov,
                                            id,
                                            img,
                                            blurred,
                                        });
                                    }
                                });
                            }
                        }
                        Err(e) => {
                            self.wall.online_error = e;
                        }
                    }
                    if self.overlay == "wallpaper" {
                        self.push_wallpapers();
                    }
                }
            }
            AppEvent::OnlineWallThumb {
                gen,
                provider,
                id,
                img,
                blurred,
            } => {
                crate::app_info::log_trace(&format!("online_thumb ok {}/{}", provider, id));
                qt::set_image(format!("wall_online/{}/{}", provider, id), Arc::new(img));
                if let Some(b) = blurred {
                    qt::set_image(
                        format!("wall_online_blur/{}/{}", provider, id),
                        Arc::new(b),
                    );
                }
                if gen == self.wall.online_gen && self.overlay == "wallpaper" {
                    self.push_wallpapers();
                }
            }
            AppEvent::OnlineWallDownloadProgress { provider, id, frac } => {
                self.wall
                    .download_prog
                    .insert(format!("{}:{}", provider, id), frac);
                if self.overlay == "wallpaper" {
                    self.push_wallpapers();
                }
            }
            AppEvent::OnlineWallDownloaded {
                provider,
                id,
                apply,
                result,
            } => {
                self.wall
                    .download_prog
                    .remove(&format!("{}:{}", provider, id));
                match result {
                    Ok(saved_path) => {
                        if apply {
                            crate::launcher::apply_wallpaper_async(
                                saved_path,
                                self.store.s.wallpaper_fit,
                                true,
                                self.sink.clone(),
                            );
                        } else {
                            self.wall.online_error = "Saved to wallpaper folder".to_string();
                        }
                    }
                    Err(e) => {
                        self.wall.online_error = e;
                    }
                }
                if self.overlay == "wallpaper" {
                    self.push_wallpapers();
                }
            }
            _ => {}
        }
    }
}
