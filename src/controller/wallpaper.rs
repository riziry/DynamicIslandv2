//! Wallpaper picker state, the Wallpapers slice, and loading local / online wallpapers.

use super::*;

pub struct WallpaperState {
    pub tab: String, // "local" | "online"
    pub current_path: String,
    pub local_files: Vec<String>,
    pub local_gen: u32,
    pub online_gen: u32,
    pub online_page: usize,
    pub online_query: String,
    pub online_items: Vec<OnlineWall>,
    pub online_has_more: bool,
    pub online_loading: bool,
    pub online_error: String,
    pub download_prog: HashMap<String, f64>,
}


impl AppController {
    pub fn push_wallpapers(&self) {
        let s = &self.store.s;
        let fit_label = match s.wallpaper_fit {
            1 => "Fit",
            2 => "Center",
            3 => "Span",
            _ => "Fill",
        };
        let local_items: Vec<Value> = self
            .wall
            .local_files
            .iter()
            .enumerate()
            .map(|(idx, p)| {
                let k = format!("wall_local/{}/{}", self.wall.local_gen, idx);
                let url = if qt::has_image(&k) {
                    format!("image://di/{}", k)
                } else {
                    String::new()
                };
                let is_cur = p.eq_ignore_ascii_case(&self.wall.current_path);
                let name = Path::new(p)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                json!({
                    "idx": idx,
                    "path": p,
                    "name": name,
                    "thumbUrl": url,
                    "isCurrent": is_cur,
                })
            })
            .collect();

        let online_items: Vec<Value> = self
            .wall
            .online_items
            .iter()
            .enumerate()
            .map(|(idx, w)| {
                let k = format!("wall_online/{}/{}", w.provider, w.id);
                let kb = format!("wall_online_blur/{}/{}", w.provider, w.id);
                let url = if qt::has_image(&k) {
                    format!("image://di/{}", k)
                } else {
                    String::new()
                };
                let blur_url = if qt::has_image(&kb) {
                    format!("image://di/{}", kb)
                } else {
                    url.clone()
                };
                let dl_key = format!("{}:{}", w.provider, w.id);
                let prog = self.wall.download_prog.get(&dl_key).copied().unwrap_or(-1.0);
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
        let pbits = purity_bits(s);
        let cats = if s.wallhaven_categories.len() == 3 {
            s.wallhaven_categories.clone()
        } else {
            "111".to_string()
        };

        qt::set_slice(
            SliceId::Wallpapers,
            &json!({
                "tab": self.wall.tab,
                "folder": s.wallpaper_dir,
                "currentPath": self.wall.current_path,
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
                "query": self.wall.online_query,
                "cats": cats,
                "purityBits": pbits,
                "blurNsfw": s.wallhaven_blur_nsfw,
                "hasWallhavenKey": !crate::store::unprotect(&s.wallhaven_key_enc).is_empty(),
                "loading": self.wall.online_loading,
                "hasMore": self.wall.online_has_more,
                "error": self.wall.online_error,
                "onlineItems": online_items,
            }),
        );
    }

    pub fn refresh_local_wallpapers(&mut self) {
        self.wall.current_path = current_wallpaper_path();
        let files = list_local_wallpapers(&self.store.s.wallpaper_dir);
        self.wall.local_gen = self.wall.local_gen.wrapping_add(1);
        let gen = self.wall.local_gen;
        qt::remove_images_with_prefix("wall_local/");
        self.wall.local_files = files.clone();

        let sink = self.sink.clone();
        thread::spawn(move || {
            for (idx, p) in files.into_iter().enumerate() {
                if let Some(img) = load_local_wall_thumb(Path::new(&p), 360) {
                    sink.send(AppEvent::LocalWallThumb { gen, idx, img });
                }
            }
        });
    }

    pub fn invalidate_online_wallpapers(&mut self) {
        self.wall.online_gen = self.wall.online_gen.wrapping_add(1);
        self.wall.online_page = 1;
        self.wall.online_items.clear();
        self.wall.online_error.clear();
        self.wall.online_loading = false;
        self.wall.online_has_more = false;
        if self.overlay == "wallpaper" && self.wall.tab == "online" {
            self.load_online_wallpapers(true);
        } else {
            self.push_wallpapers();
        }
    }

    pub fn load_online_wallpapers(&mut self, reset: bool) {
        if self.wall.online_loading && !reset {
            return;
        }
        if reset {
            self.wall.online_gen = self.wall.online_gen.wrapping_add(1);
            self.wall.online_page = 1;
            self.wall.online_items.clear();
            self.wall.online_error.clear();
        } else {
            self.wall.online_page += 1;
        }
        self.wall.online_loading = true;
        let gen = self.wall.online_gen;
        let prov = self.store.s.online_provider.clone();
        let sort = self.store.s.online_sort;
        let q = self.wall.online_query.clone();
        let page = self.wall.online_page;
        let wh_key = crate::store::unprotect(&self.store.s.wallhaven_key_enc);
        let purity = purity_bits(&self.store.s);
        let cats = self.store.s.wallhaven_categories.clone();
        let atleast = self.store.s.wallhaven_atleast.clone();
        let sink = self.sink.clone();

        self.push_wallpapers();

        thread::spawn(move || {
            let res = crate::launcher::fetch_online_wallpapers(
                &prov, sort, &q, page, &wh_key, &purity, &cats, &atleast,
            );
            sink.send(AppEvent::OnlineWallsLoaded { gen, items: res });
        });
    }

}
