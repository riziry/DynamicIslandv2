//! The wallpaper picker: the local folder's pictures, online lists (Wallhaven, Konachan, …),
//! downloads, and the wallpaper's color seed (the "Wallpaper" palette follows it).
//!
//! Owns the picker's state. Loading runs on worker threads that answer with `AppEvent`s; the
//! caller passes those back in and decides when to re-publish.

use crate::launcher::{
    current_wallpaper_path, download_online_wall, list_local_wallpapers, load_local_wall_thumb,
    online_label, online_searchable, online_sorts, purity_bits, OnlineWall, ONLINE_PROVIDERS,
};
use crate::qt;
use crate::services::{AppEvent, EventSink};
use crate::store::AppSettings;
use crate::theme::Color;
use rand::seq::SliceRandom;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;

pub struct Wallpapers {
    /// the wallpaper's main color (the "Wallpaper" palette is made from it)
    seed: Color,
    tab: String, // "local" | "online"
    current_path: String,
    local_files: Vec<String>,
    /// bumped per folder listing: thumbnails for an older listing are dropped
    local_gen: u32,
    /// bumped per online search: pages and thumbnails for an older one are dropped
    online_gen: u32,
    online_page: usize,
    online_query: String,
    online_items: Vec<OnlineWall>,
    online_has_more: bool,
    online_loading: bool,
    online_error: String,
    /// "provider:id" → download progress 0..1
    download_prog: HashMap<String, f64>,
}

impl Wallpapers {
    pub fn new(seed: Color, current_path: String) -> Self {
        Self {
            seed,
            tab: "local".to_string(),
            current_path,
            local_files: Vec::new(),
            local_gen: 0,
            online_gen: 0,
            online_page: 1,
            online_query: String::new(),
            online_items: Vec::new(),
            online_has_more: false,
            online_loading: false,
            online_error: String::new(),
            download_prog: HashMap::new(),
        }
    }

    pub fn seed(&self) -> Color {
        self.seed
    }

    pub fn current_path(&self) -> &str {
        &self.current_path
    }

    pub fn online_tab(&self) -> bool {
        self.tab == "online"
    }

    pub fn set_tab(&mut self, tab: &str) {
        self.tab = if tab == "online" { "online".into() } else { "local".into() };
    }

    pub fn local_empty(&self) -> bool {
        self.local_files.is_empty()
    }

    pub fn online_loading(&self) -> bool {
        self.online_loading
    }

    /// The online list is empty or from another provider than the one picked now.
    pub fn online_stale(&self, provider: &str) -> bool {
        self.online_items.is_empty()
            || self.online_items.first().is_some_and(|w| w.provider.as_str() != provider)
    }

    /// "Load more" applies: there's another page and none is loading.
    pub fn can_load_more(&self) -> bool {
        self.online_has_more && !self.online_loading
    }

    pub fn set_query(&mut self, q: String) {
        self.online_query = q;
    }

    pub fn clear_query(&mut self) {
        self.online_query.clear();
    }

    /// `--ipc wallsearch`: the online tab with this query, marked as loading so opening the
    /// overlay doesn't start a second search before this one.
    pub fn prepare_search(&mut self, q: String) {
        self.tab = "online".to_string();
        self.online_query = q;
        self.online_loading = true;
    }

    /// A wallpaper was applied (by us or found on resume).
    pub fn set_applied(&mut self, path: String, seed: Color) {
        self.current_path = path;
        self.seed = seed;
    }

    /// Lists the folder again; thumbnails load on a worker (`AppEvent::LocalWallThumb`).
    pub fn refresh_local(&mut self, dir: &str, sink: &EventSink) {
        self.current_path = current_wallpaper_path();
        let files = list_local_wallpapers(dir);
        self.local_gen = self.local_gen.wrapping_add(1);
        let gen = self.local_gen;
        qt::remove_images_with_prefix("wall_local/");
        self.local_files = files.clone();
        let sink = sink.clone();
        thread::spawn(move || {
            for (idx, p) in files.into_iter().enumerate() {
                if let Some(img) = load_local_wall_thumb(Path::new(&p), 360) {
                    sink.send(AppEvent::LocalWallThumb { gen, idx, img });
                }
            }
        });
    }

    /// A picture other than the current one, for Shuffle.
    pub fn shuffle_pick(&self) -> Option<String> {
        let candidates: Vec<&String> = self
            .local_files
            .iter()
            .filter(|p| !p.eq_ignore_ascii_case(&self.current_path))
            .collect();
        candidates.choose(&mut rand::thread_rng()).map(|s| s.to_string())
    }

    /// The online filters changed: the list starts over (the caller loads it again or re-publishes).
    pub fn reset_online(&mut self) {
        self.online_gen = self.online_gen.wrapping_add(1);
        self.online_page = 1;
        self.online_items.clear();
        self.online_error.clear();
        self.online_loading = false;
        self.online_has_more = false;
    }

    /// Loads the first page (`reset`) or the next one on a worker (`AppEvent::OnlineWallsLoaded`).
    /// False when a page is already loading and this isn't a fresh start.
    pub fn load_online(&mut self, reset: bool, s: &AppSettings, sink: &EventSink) -> bool {
        if self.online_loading && !reset {
            return false;
        }
        if reset {
            self.online_gen = self.online_gen.wrapping_add(1);
            self.online_page = 1;
            self.online_items.clear();
            self.online_error.clear();
        } else {
            self.online_page += 1;
        }
        self.online_loading = true;
        let gen = self.online_gen;
        let prov = s.online_provider.clone();
        let sort = s.online_sort;
        let q = self.online_query.clone();
        let page = self.online_page;
        let wh_key = crate::store::unprotect(&s.wallhaven_key_enc);
        let purity = purity_bits(s);
        let cats = s.wallhaven_categories.clone();
        let atleast = s.wallhaven_atleast.clone();
        let sink = sink.clone();
        thread::spawn(move || {
            let res = crate::launcher::fetch_online_wallpapers(
                &prov, sort, &q, page, &wh_key, &purity, &cats, &atleast,
            );
            sink.send(AppEvent::OnlineWallsLoaded { gen, items: res });
        });
        true
    }

    /// A local thumbnail loaded. False when it was for an older listing.
    pub fn on_local_thumb(&self, gen: u32, idx: usize, img: crate::gfx::BgraImage) -> bool {
        if gen != self.local_gen {
            return false;
        }
        qt::set_image(format!("wall_local/{}/{}", gen, idx), Arc::new(img));
        true
    }

    /// A page of online results came in: its thumbnails load on 6 workers. False when it was for
    /// an older search.
    pub fn on_online_loaded(
        &mut self,
        gen: u32,
        items: Result<(Vec<OnlineWall>, bool), String>,
        s: &AppSettings,
        sink: &EventSink,
    ) -> bool {
        if gen != self.online_gen {
            return false;
        }
        self.online_loading = false;
        match items {
            Ok((list, more)) => {
                crate::app_info::log_trace(&format!(
                    "online_walls loaded prov={} count={} nsfw={} purity={} more={}",
                    list.first().map(|w| w.provider.as_str()).unwrap_or("-"),
                    list.len(),
                    list.iter().filter(|w| w.nsfw).count(),
                    purity_bits(s),
                    more
                ));
                self.online_has_more = more;
                type Job = (String, String, String, bool);
                let queue: Arc<Mutex<VecDeque<Job>>> = Arc::new(Mutex::new(
                    list.iter()
                        .filter(|w| !qt::has_image(&format!("wall_online/{}/{}", w.provider, w.id)))
                        .map(|w| (w.provider.clone(), w.id.clone(), w.thumb.clone(), w.nsfw))
                        .collect(),
                ));
                self.online_items.extend(list);
                for _ in 0..6 {
                    let q = Arc::clone(&queue);
                    let sink = sink.clone();
                    thread::spawn(move || loop {
                        let job = {
                            let Ok(mut g) = q.lock() else { break };
                            g.pop_front()
                        };
                        let Some((prov, id, url, nsfw)) = job else { break };
                        if let Some(img) = crate::launcher::fetch_online_thumb(&url) {
                            let blurred = if nsfw { Some(img.blurred(18)) } else { None };
                            sink.send(AppEvent::OnlineWallThumb { gen, provider: prov, id, img, blurred });
                        }
                    });
                }
            }
            Err(e) => self.online_error = e,
        }
        true
    }

    /// An online thumbnail loaded (kept whatever the search: the same picture may show again).
    /// True when it belongs to the list on screen.
    pub fn on_online_thumb(
        &self,
        gen: u32,
        provider: &str,
        id: &str,
        img: crate::gfx::BgraImage,
        blurred: Option<crate::gfx::BgraImage>,
    ) -> bool {
        crate::app_info::log_trace(&format!("online_thumb ok {}/{}", provider, id));
        qt::set_image(format!("wall_online/{}/{}", provider, id), Arc::new(img));
        if let Some(b) = blurred {
            qt::set_image(format!("wall_online_blur/{}/{}", provider, id), Arc::new(b));
        }
        gen == self.online_gen
    }

    /// Downloads the online picture at `idx` into `dir` on a worker (progress and the result come
    /// back as `AppEvent`s). False when it isn't there or is already downloading.
    pub fn start_download(&mut self, idx: usize, dir: PathBuf, apply: bool, sink: &EventSink) -> bool {
        let Some(item) = self.online_items.get(idx).cloned() else {
            return false;
        };
        let dl_key = format!("{}:{}", item.provider, item.id);
        if self.download_prog.contains_key(&dl_key) {
            return false;
        }
        self.download_prog.insert(dl_key, 0.01);
        let sink = sink.clone();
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
            sink.send(AppEvent::OnlineWallDownloaded { provider: prov, id, apply, result: res });
        });
        true
    }

    pub fn on_download_progress(&mut self, provider: &str, id: &str, frac: f64) {
        self.download_prog.insert(format!("{}:{}", provider, id), frac);
    }

    /// A download finished. Returns the saved file when it should be applied now.
    pub fn on_downloaded(&mut self, provider: &str, id: &str, apply: bool, result: Result<String, String>) -> Option<String> {
        self.download_prog.remove(&format!("{}:{}", provider, id));
        match result {
            Ok(saved) if apply => Some(saved),
            Ok(_) => {
                self.online_error = "Saved to wallpaper folder".to_string();
                None
            }
            Err(e) => {
                self.online_error = e;
                None
            }
        }
    }

    /// The Wallpapers slice.
    pub fn slice(&self, s: &AppSettings) -> Value {
        let fit_label = match s.wallpaper_fit {
            1 => "Fit",
            2 => "Center",
            3 => "Span",
            _ => "Fill",
        };
        let local_items: Vec<Value> = self
            .local_files
            .iter()
            .enumerate()
            .map(|(idx, p)| {
                let k = format!("wall_local/{}/{}", self.local_gen, idx);
                let url = if qt::has_image(&k) { format!("image://flux/{}", k) } else { String::new() };
                let name = Path::new(p).file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                json!({
                    "idx": idx,
                    "path": p,
                    "name": name,
                    "thumbUrl": url,
                    "isCurrent": p.eq_ignore_ascii_case(&self.current_path),
                })
            })
            .collect();

        let online_items: Vec<Value> = self
            .online_items
            .iter()
            .enumerate()
            .map(|(idx, w)| {
                let k = format!("wall_online/{}/{}", w.provider, w.id);
                let kb = format!("wall_online_blur/{}/{}", w.provider, w.id);
                let url = if qt::has_image(&k) { format!("image://flux/{}", k) } else { String::new() };
                let blur_url = if qt::has_image(&kb) { format!("image://flux/{}", kb) } else { url.clone() };
                let prog = self
                    .download_prog
                    .get(&format!("{}:{}", w.provider, w.id))
                    .copied()
                    .unwrap_or(-1.0);
                json!({
                    "idx": idx,
                    "id": w.id,
                    "provider": w.provider,
                    "title": w.title,
                    "res": w.res,
                    "nsfw": w.nsfw,
                    "thumbUrl": url,
                    "blurUrl": blur_url,
                    "pageUrl": w.page,
                    "downloading": prog >= 0.0,
                    "progress": prog.max(0.0),
                })
            })
            .collect();

        let provs: Vec<Value> = ONLINE_PROVIDERS
            .iter()
            .map(|&p| json!({ "id": p, "label": online_label(p) }))
            .collect();
        let sorts: Vec<&str> = online_sorts(&s.online_provider).to_vec();
        let cats = if s.wallhaven_categories.len() == 3 {
            s.wallhaven_categories.clone()
        } else {
            "111".to_string()
        };

        json!({
            "tab": self.tab,
            "folder": s.wallpaper_dir,
            "currentPath": self.current_path,
            "fit": s.wallpaper_fit,
            "fitLabel": fit_label,
            "localCount": local_items.len(),
            "localItems": local_items,
            "onlineProvider": s.online_provider,
            "onlineProviderLabel": online_label(&s.online_provider),
            "onlineProviders": provs,
            "onlineSort": s.online_sort,
            "onlineSorts": sorts,
            "searchable": online_searchable(&s.online_provider),
            "query": self.online_query,
            "cats": cats,
            "purityBits": purity_bits(s),
            "blurNsfw": s.wallhaven_blur_nsfw,
            "hasWallhavenKey": !crate::store::unprotect(&s.wallhaven_key_enc).is_empty(),
            "loading": self.online_loading,
            "hasMore": self.online_has_more,
            "error": self.online_error,
            "onlineItems": online_items,
        })
    }
}
