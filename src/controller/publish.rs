//! Publishing: one `push_*` per QML slice. Each asks its subsystem for the JSON and hands it to
//! the bridge; the Settings slice (settings plus what the services report) is composed here.

use super::*;
use crate::app_info::{data_dir, REPO, VERSION};
use crate::features::notifications::is_muted;
use crate::features::pages::{label_glyph, HOME_SHORTCUT_CATALOG};
use crate::features::{theme, todos};
use crate::launcher::purity_bits;
use crate::qt::SliceId;
use crate::store::{is_startup, DEFAULT_HOTKEYS, DEFAULT_PROMPT};
use serde_json::{json, Value};

impl AppController {
    pub fn push_all_slices(&mut self) {
        self.push_theme();
        self.push_settings();
        self.push_media();
        self.push_timer();
        self.push_todos();
        self.push_shelf();
        self.push_stats();
        self.push_ai();
        self.push_games();
        self.push_launcher();
        self.push_wallpapers();
        self.push_active_event();
        self.push_windows();
        self.push_island();
        self.push_lyrics();
        qt::sync_tray(self.store.s.do_not_disturb, self.toggles.caffeine());
    }

    pub fn push_theme(&self) {
        qt::set_slice(SliceId::Theme, &theme::slice(&self.store.s, self.walls.seed()));
    }

    pub fn push_media(&self) {
        let v = self.media.slice(Instant::now(), self.svc.volume(), self.store.s.waveform);
        qt::set_slice(SliceId::Media, &v);
    }

    pub fn push_lyrics(&self) {
        qt::set_slice(SliceId::Lyrics, &self.lyrics.slice(&self.store.s));
    }

    pub fn push_timer(&self) {
        qt::set_slice(SliceId::Timer, &self.timer.slice(&self.store.s));
    }

    pub fn push_todos(&self) {
        qt::set_slice(SliceId::Todos, &todos::slice(&self.store.todos, &self.store.s));
    }

    /// Rebuilds the Shelf's file list (slow: thumbnails) and sends the slice.
    pub fn push_shelf(&mut self) {
        self.shelf.rebuild(&mut self.store.s.shelf_items);
        self.publish_shelf();
    }

    /// Sends the Shelf slice with the cached file list (cheap: every copy can call it).
    pub fn publish_shelf(&self) {
        qt::set_slice(SliceId::Shelf, &self.shelf.slice(&self.store.s, self.clip.history()));
    }

    /// Fresh System stats (a temperature read starts on a worker) and the slice.
    pub(crate) fn refresh_stats(&mut self) {
        self.system.refresh(&self.sink);
        self.push_stats();
    }

    pub fn push_stats(&self) {
        qt::set_slice(SliceId::Stats, &self.system.slice(&self.tokens()));
    }

    pub fn push_ai(&self) {
        qt::set_slice(SliceId::Ai, &self.ai.slice(&self.store.s, &self.tokens()));
    }

    pub fn push_games(&self) {
        let js = self.games.to_json(&self.store.s, &self.tokens(), Instant::now());
        qt::set_slice(SliceId::Games, &js);
    }

    /// Runs the launcher's search for its query and sends the slice.
    pub fn push_launcher(&mut self) {
        self.launcher.refresh(&self.store.s);
        qt::set_slice(SliceId::Launcher, &self.launcher.slice(&self.store.s));
    }

    pub fn push_wallpapers(&self) {
        qt::set_slice(SliceId::Wallpapers, &self.walls.slice(&self.store.s));
    }

    pub fn push_active_event(&self) {
        qt::set_slice(SliceId::ActiveEvent, &self.toasts.slice(Instant::now(), self.hover_paused()));
    }

    pub fn push_windows(&self) {
        let v = self.windows.slice(self.svc.updater_snapshot(), self.store.first_run);
        qt::set_slice(SliceId::Windows, &v);
    }

    /// The Settings slice: every setting (settings.json names) plus lists and statuses the
    /// Settings window shows.
    pub fn push_settings(&self) {
        let s = &self.store.s;
        let hk_rows: Vec<Value> = DEFAULT_HOTKEYS
            .iter()
            .map(|&(id, def_combo, label)| {
                json!({
                    "id": id,
                    "label": label,
                    "combo": s.hotkeys.get(id).cloned().unwrap_or_default(),
                    "defaultCombo": def_combo,
                    "conflict": self.svc.hotkeys.failed.contains(id),
                })
            })
            .collect();

        let page_rows: Vec<Value> = self
            .ordered_pages(true)
            .iter()
            .map(|k| {
                let (mut lbl, glyph) = label_glyph(k);
                let note = match k.as_str() {
                    "home" => "Always on",
                    "media" => "Only while something is playing",
                    _ => "",
                };
                if k == "ai" {
                    lbl = "AI chat";
                }
                json!({
                    "key": k,
                    "label": lbl,
                    "glyph": glyph,
                    "note": note,
                    "visible": k == "home" || !s.hidden_pages.contains(k),
                    "canHide": k != "home",
                })
            })
            .collect();

        let active_tiles = pages::home_shortcuts(s);
        let tile_catalog: Vec<Value> = HOME_SHORTCUT_CATALOG
            .iter()
            .map(|&(id, glyph, label)| {
                let order = active_tiles.iter().position(|x| x == id).map(|i| (i + 1) as i32).unwrap_or(0);
                json!({ "id": id, "glyph": glyph, "label": label, "selected": order > 0, "order": order })
            })
            .collect();

        let recent_chips: Vec<Value> = self
            .svc
            .notify
            .as_ref()
            .map(|n| n.recent_apps())
            .unwrap_or_default()
            .into_iter()
            .map(|app| {
                let muted = is_muted(&app, &s.notify_muted);
                json!({ "name": app, "muted": muted })
            })
            .collect();

        let mut raw = serde_json::to_value(s).unwrap_or_else(|_| json!({}));
        if let Some(obj) = raw.as_object_mut() {
            let svc = &self.svc;
            let extra = json!({
                "startup": is_startup(),
                "hotkeyRows": hk_rows,
                "pageRows": page_rows,
                "homeCatalog": tile_catalog,
                "recentNotifyApps": recent_chips,
                "notifyStatus": self.notes.status(),
                "notifyMutedCsv": s.notify_muted.join(", "),
                "audioAvailable": svc.audio.as_ref().is_some_and(|a| a.available),
                "brightnessAvailable": svc.brightness.as_ref().is_some_and(|b| b.is_available()),
                "mediaAvailable": svc.media.as_ref().is_some_and(|m| m.is_available()),
                "btAvailable": svc.bt.as_ref().is_some_and(|b| b.available),
                "appsIndexedCount": self.launcher.apps().apps.len(),
                // the launcher's file index: how many names (-1 before the first build), building now
                "fileIndexCount": self.launcher.files_status().0.map_or(-1, |n| n as i64),
                "fileIndexBusy": self.launcher.files_status().1,
                "dataDir": data_dir().to_string_lossy(),
                "configProblems": self.store.conf.problems(),
                "version": VERSION,
                "repo": REPO,
                "defaultPrompt": DEFAULT_PROMPT,
                "hasWallhavenKey": !crate::store::unprotect(&s.wallhaven_key_enc).is_empty(),
                "wallhavenPurityBitsResolved": purity_bits(s),
                // Settings → Home → Weather: what the city resolved to, or why it didn't
                "weatherStatus": self.weather.status_text(&s.weather_city),
                "weatherOk": self.weather.has_reading(),
            });
            if let Value::Object(extra) = extra {
                obj.extend(extra);
            }
        }
        qt::set_slice(SliceId::Settings, &raw);
    }
}
