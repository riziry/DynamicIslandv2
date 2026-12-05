//! The Settings slice and the Windows slice (which auxiliary windows are open).

use super::*;

impl AppController {
    pub fn push_settings(&self) {
        let s = &self.store.s;
        let hk_rows: Vec<Value> = DEFAULT_HOTKEYS
            .iter()
            .map(|&(id, def_combo, label)| {
                let cur = s.hotkeys.get(id).cloned().unwrap_or_default();
                json!({
                    "id": id,
                    "label": label,
                    "combo": cur,
                    "defaultCombo": def_combo,
                    "conflict": self.hotkeys.failed.contains(id),
                })
            })
            .collect();

        let all_ordered = self.ordered_pages(true);
        let page_rows: Vec<Value> = all_ordered
            .iter()
            .map(|k| {
                let (lbl, glyph, note) = match k.as_str() {
                    "home" => ("Home", "\u{E80F}", "Always on"),
                    "media" => ("Media", "\u{E8D6}", "Only while something is playing"),
                    "ai" => ("AI chat", "\u{E8BD}", ""),
                    "timer" => ("Timer", "\u{E916}", ""),
                    "todo" => ("To-do", "\u{E9D5}", ""),
                    "shelf" => ("Shelf", "\u{E8B7}", ""),
                    "system" => ("System", "\u{E9D9}", ""),
                    "games" => ("Games", "\u{E7FC}", ""),
                    _ => ("Home", "\u{E80F}", ""),
                };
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

        let active_tiles = self.active_home_shortcuts();
        let tile_catalog: Vec<Value> = HOME_SHORTCUT_CATALOG
            .iter()
            .map(|&(id, glyph, label)| {
                let order = active_tiles
                    .iter()
                    .position(|x| x == id)
                    .map(|i| (i + 1) as i32)
                    .unwrap_or(0);
                json!({
                    "id": id,
                    "glyph": glyph,
                    "label": label,
                    "selected": order > 0,
                    "order": order,
                })
            })
            .collect();

        let recent_apps = self
            .notify_svc
            .as_ref()
            .map(|n| n.recent_apps())
            .unwrap_or_default();
        let recent_chips: Vec<Value> = recent_apps
            .into_iter()
            .map(|app| {
                let low = app.to_ascii_lowercase();
                let muted = s
                    .notify_muted
                    .iter()
                    .any(|m| !m.trim().is_empty() && low.contains(&m.trim().to_ascii_lowercase()));
                json!({ "name": app, "muted": muted })
            })
            .collect();

        let mut raw = serde_json::to_value(s).unwrap_or_else(|_| json!({}));
        if let Some(obj) = raw.as_object_mut() {
            obj.insert("startup".into(), json!(is_startup()));
            obj.insert("hotkeyRows".into(), json!(hk_rows));
            obj.insert("pageRows".into(), json!(page_rows));
            obj.insert("homeCatalog".into(), json!(tile_catalog));
            obj.insert("recentNotifyApps".into(), json!(recent_chips));
            obj.insert("notifyStatus".into(), json!(self.notify_status));
            obj.insert("notifyMutedCsv".into(), json!(s.notify_muted.join(", ")));
            obj.insert(
                "audioAvailable".into(),
                json!(self.audio.as_ref().map(|a| a.available).unwrap_or(false)),
            );
            obj.insert(
                "brightnessAvailable".into(),
                json!(self
                    .brightness
                    .as_ref()
                    .map(|b| b.is_available())
                    .unwrap_or(false)),
            );
            obj.insert(
                "mediaAvailable".into(),
                json!(self
                    .media_svc
                    .as_ref()
                    .map(|m| m.is_available())
                    .unwrap_or(false)),
            );
            obj.insert(
                "btAvailable".into(),
                json!(self.bt_svc.as_ref().map(|b| b.available).unwrap_or(false)),
            );
            obj.insert("appsIndexedCount".into(), json!(self.apps.apps.len()));
            obj.insert("dataDir".into(), json!(data_dir().to_string_lossy()));
            obj.insert("configProblems".into(), json!(self.store.conf.problems()));
            obj.insert("version".into(), json!(VERSION));
            obj.insert("repo".into(), json!(REPO));
            obj.insert("defaultPrompt".into(), json!(DEFAULT_PROMPT));
            obj.insert(
                "hasWallhavenKey".into(),
                json!(!crate::store::unprotect(&s.wallhaven_key_enc).is_empty()),
            );
            obj.insert("wallhavenPurityBitsResolved".into(), json!(purity_bits(s)));
            // Settings → Home → Weather: what the city resolved to, or why it didn't
            let weather_status = if s.weather_city.trim().is_empty() {
                "Off: type a city to show the weather on Home.".to_string()
            } else if let Some(w) = &self.weather {
                let (label, _) = crate::weather::describe(w.code, w.is_day);
                format!("{} · {} {}", w.place, crate::weather::deg(w.temp), label.to_lowercase())
            } else if !self.weather_error.is_empty() {
                format!("Couldn't load: {}", self.weather_error)
            } else {
                "Looking it up…".to_string()
            };
            obj.insert("weatherStatus".into(), json!(weather_status));
            obj.insert("weatherOk".into(), json!(self.weather.is_some()));
        }
        qt::set_slice(SliceId::Settings, &raw);
    }

    pub fn push_windows(&self) {
        let upd = self
            .updater
            .as_ref()
            .map(|u| u.snapshot())
            .unwrap_or_default();
        let state_str = match upd.state {
            UpdateState::Idle => "idle",
            UpdateState::Checking => "checking",
            UpdateState::UpToDate => "upToDate",
            UpdateState::Available => "available",
            UpdateState::Downloading => "downloading",
            UpdateState::Installing => "installing",
            UpdateState::Error => "error",
        };
        qt::set_slice(
            SliceId::Windows,
            &json!({
                "settingsOpen": self.settings_open,
                "settingsSection": self.settings_section,
                "wizardOpen": self.wizard_open,
                "wizardStep": self.wizard_step,
                "todoFloatFromIsland": self.todo_float_from_island,
                "todoFloatPing": self.todo_float_ping,
                "installed": installer::is_installed(),
                "runningInstalled": installer::running_installed(),
                "installDir": installer::install_dir().to_string_lossy(),
                "hasDesktopShortcut": installer::has_desktop_shortcut(),
                "startup": is_startup(),
                "firstRun": self.store.first_run,
                "updater": {
                    "state": state_str,
                    "latestVersion": upd.latest_version,
                    "pageUrl": upd.page_url,
                    "hasAsset": !upd.asset_url.is_empty(),
                    "error": upd.error,
                    "progress": (upd.progress * 100.0).round() as i32,
                }
            }),
        );
    }

    // ========================================================================
    // Toast Queue & Island Expand/Collapse
    // ========================================================================
}
