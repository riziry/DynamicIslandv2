//! App index (for the launcher) and wallpaper events (local thumbnails, online lists, downloads, applied).

use super::*;
use crate::features::toasts::{ToastEvent, PRI_SYSTEM};
use std::path::Path;
use std::sync::Arc;

impl AppController {
    pub(super) fn on_launcher_event(&mut self, ev: AppEvent) {
        let walls_open = self.shell.overlay == "wallpaper";
        match ev {
            AppEvent::AppsIndexed(list) => {
                self.launcher.apps_mut().set_indexed(list);
                if let Some(ms) = &self.svc.media {
                    ms.update_aumid_names(self.launcher.apps().aumid_names.clone());
                }
                self.push_settings();
                if self.shell.overlay == "launcher" {
                    self.push_launcher();
                }
            }
            AppEvent::FilesIndexed { gen, index } => {
                // a fresh file index: the results on screen may change with it, and Settings
                // shows how many names it holds
                if self.launcher.on_files_indexed(gen, index, Instant::now()) {
                    self.push_settings();
                    if self.shell.overlay == "launcher" {
                        self.push_launcher();
                        self.push_island();
                    }
                }
            }
            AppEvent::AppIconsBatch(batch) => {
                for (idx, img) in &batch {
                    qt::set_image(format!("app/{}", idx), Arc::new(img.clone()));
                }
                self.launcher.apps_mut().apply_icon_batch(batch);
                if self.shell.overlay == "launcher" {
                    self.push_launcher();
                }
            }
            AppEvent::WallpaperApplied { path, announce, thumb: _, seed } => {
                self.walls.set_applied(path.clone(), seed);
                if self.store.s.palette == "wallpaper" {
                    self.push_theme();
                }
                if walls_open {
                    self.push_wallpapers();
                }
                if announce {
                    let fname = Path::new(&path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Wallpaper")
                        .to_string();
                    let note = ToastEvent::system("wall", PRI_SYSTEM, 2600)
                        .queueable()
                        .glyph("\u{E91B}")
                        .accent(self.accent())
                        .title("Wallpaper applied")
                        .subtitle(fname);
                    self.post_toast(note);
                }
            }
            AppEvent::LocalWallThumb { gen, idx, img } => {
                if self.walls.on_local_thumb(gen, idx, img) && walls_open {
                    self.push_wallpapers();
                }
            }
            AppEvent::OnlineWallsLoaded { gen, items } => {
                if self.walls.on_online_loaded(gen, items, &self.store.s, &self.sink) && walls_open {
                    self.push_wallpapers();
                }
            }
            AppEvent::OnlineWallThumb { gen, provider, id, img, blurred } => {
                if self.walls.on_online_thumb(gen, &provider, &id, img, blurred) && walls_open {
                    self.push_wallpapers();
                }
            }
            AppEvent::OnlineWallDownloadProgress { provider, id, frac } => {
                self.walls.on_download_progress(&provider, &id, frac);
                if walls_open {
                    self.push_wallpapers();
                }
            }
            AppEvent::OnlineWallDownloaded { provider, id, apply, result } => {
                if let Some(saved) = self.walls.on_downloaded(&provider, &id, apply, result) {
                    crate::launcher::apply_wallpaper_async(
                        saved,
                        self.store.s.wallpaper_fit,
                        true,
                        self.sink.clone(),
                    );
                }
                if walls_open {
                    self.push_wallpapers();
                }
            }
            _ => {}
        }
    }
}
