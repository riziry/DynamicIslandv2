//! Settings window.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn act_settings(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            // ================================================================
            // Settings Window Actions
            // ================================================================
            "settings:open" => {
                let sec = val_str(&payload);
                self.open_settings(if sec.is_empty() { None } else { Some(&sec) });
            }
            "settings:close" => {
                self.settings_open = false;
                self.store.save_settings();
                self.push_windows();
            }
            // The sidebar changed the open section: remember it, so the next push of the windows
            // data carries it (no push of its own, the window already shows it).
            "settings:section" => {
                let sec = val_str(&payload);
                if !sec.is_empty() {
                    self.settings_section = sec;
                }
            }
            "settings:set" => {
                let key = payload
                    .get("key")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let raw_v = match payload.get("value") {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Bool(b)) => b.to_string(),
                    Some(Value::Number(n)) => n.to_string(),
                    _ => String::new(),
                };
                if key == "WallhavenKeyPlain" {
                    self.store.s.wallhaven_key_enc = protect(&raw_v);
                    self.store.save_settings();
                    self.push_settings();
                    self.invalidate_online_wallpapers();
                    return;
                }
                if key == "WallhavenPurity" {
                    if let Ok(ch) = raw_v.parse::<i32>() {
                        self.store.s.wallhaven_purity = ch;
                        self.store.s.wallhaven_purity_bits = purity_from_choice(ch).to_string();
                        self.store.save_settings();
                        self.push_settings();
                        self.invalidate_online_wallpapers();
                        return;
                    }
                }
                if key == "DoNotDisturb" {
                    let on = matches!(raw_v.as_str(), "true" | "1");
                    self.set_do_not_disturb(on);
                    return;
                }
                if self.store.s.set_by_name(&key, &raw_v) {
                    // Geometry sliders fire on every mouse move while dragged: refreshing every
                    // slice (shelf re-extracts shell thumbnails, wallpapers, AI...) and writing
                    // settings.json each time froze the main thread. Only the island and the
                    // settings page depend on these, and the disk write is debounced.
                    if matches!(
                        key.to_ascii_lowercase().as_str(),
                        "offsetx" | "offsety" | "scale" | "expandedwidth" | "size"
                    ) {
                        self.settings_save_due = Some(now + Duration::from_millis(500));
                        self.push_settings();
                        self.push_island();
                        self.update_topology();
                        return;
                    }
                    if matches!(
                        key.to_ascii_lowercase().as_str(),
                        "weathercity" | "weatherfahrenheit"
                    ) {
                        // only Home and the settings page show it; fetch for the new city now
                        self.store.save_settings();
                        self.reset_weather();
                        return;
                    }
                    if key.eq_ignore_ascii_case("Lyrics") {
                        self.store.save_settings();
                        self.reset_lyrics();
                        self.push_settings();
                        return;
                    }
                    if key.eq_ignore_ascii_case("LyricsDelay") {
                        // clicked a few times in a row: one write; only lyrics depend on it
                        self.settings_save_due = Some(now + Duration::from_millis(600));
                        self.push_settings();
                        self.push_lyrics();
                        self.update_pill_lyric(now);
                        return;
                    }
                    if key.eq_ignore_ascii_case("ClipHistory") && !self.store.s.clip_history {
                        // off means forgotten, not hidden
                        self.clips.clear();
                        self.publish_shelf();
                    }
                    if key.eq_ignore_ascii_case("LinuxWinKeys") {
                        if let (Some(host), Some(wk)) = (&self.msg_host, &mut self.winkeys) {
                            wk.apply(host.hwnd, self.store.s.linux_win_keys);
                        }
                    }
                    let online_changed = matches!(
                        key.to_ascii_lowercase().as_str(),
                        "onlineprovider"
                            | "onlinesort"
                            | "wallhavenpuritybits"
                            | "wallhavencategories"
                            | "wallhavenatleast"
                    );
                    if key.eq_ignore_ascii_case("OnlineProvider") {
                        self.wall.online_query.clear();
                    }
                    self.store.save_settings();
                    self.push_theme();
                    self.push_settings();
                    self.push_timer();
                    self.push_shelf();
                    self.push_ai();
                    if online_changed {
                        self.invalidate_online_wallpapers();
                    } else {
                        self.push_wallpapers();
                    }
                    self.push_island();
                    self.update_topology();
                }
            }
            "settings:setStartup" => {
                let on = val_bool(&payload, false);
                let exe = if installer::is_installed() {
                    Some(installer::installed_exe())
                } else {
                    None
                };
                set_startup(on, exe.as_deref());
                self.push_settings();
                self.push_windows();
            }
            "settings:previewWelcome" => {
                self.preview_welcome();
            }
            "settings:sampleEvent" => {
                let acc = self.tokens().accent.to_qml();
                let dur = self.store.s.system_ms.max(1500) as u64;
                self.post_toast(ToastEvent {
                    key: "sample".into(),
                    kind: "system".into(),
                    priority: PRI_SYSTEM,
                    queueable: false,
                    duration_ms: dur,
                    glyph: "\u{E945}".into(),
                    accent: acc,
                    title: "Motion preview".into(),
                    subtitle: "Spring physics & transitions live".into(),
                    body: String::new(),
                    app_name: String::new(),
                    value: 0.0,
                    value_text: String::new(),
                    interactive_slider: String::new(),
                    icon_url: String::new(),
                    count: 1,
                    started_at: now,
                    remain_ms: dur,
                    click_action: ToastAction::None,
                });
            }
            "settings:resetCustomTheme" => {
                self.store.s.custom_accent = "#7aa2f7".into();
                self.store.s.custom_accent2 = "#bb9af7".into();
                self.store.s.tint_hue = 0.64;
                self.store.s.tint_strength = 0.25;
                self.store.s.depth = 0.4;
                self.store.save_settings();
                self.push_theme();
                self.push_settings();
            }
            "settings:resetPos" => {
                self.store.s.offset_x = 0;
                self.store.s.offset_y = 0;
                self.settings_save_due = None;
                self.store.save_settings();
                self.push_settings();
                self.push_island();
                self.update_topology();
            }
            "settings:movePage" => {
                let k = payload.get("key").and_then(|v| v.as_str()).unwrap_or("");
                let dir = payload.get("dir").and_then(|v| v.as_i64()).unwrap_or(0) as isize;
                let mut order = self.ordered_pages(true);
                if let Some(pos) = order.iter().position(|x| x == k) {
                    let next = pos as isize + dir;
                    if next >= 0 && (next as usize) < order.len() {
                        order.swap(pos, next as usize);
                        self.store.s.page_order = order;
                        self.store.save_settings();
                        self.push_settings();
                        self.push_island();
                    }
                }
            }
            "settings:togglePageVis" => {
                let k = val_str(&payload);
                if k != "home" && ALL_PAGES.contains(&k.as_str()) {
                    if let Some(pos) = self.store.s.hidden_pages.iter().position(|x| x == &k) {
                        self.store.s.hidden_pages.remove(pos);
                    } else {
                        self.store.s.hidden_pages.push(k);
                    }
                    self.store.save_settings();
                    self.push_settings();
                    self.push_island();
                }
            }
            "settings:resetPages" => {
                self.store.s.page_order.clear();
                self.store.s.hidden_pages.clear();
                self.store.save_settings();
                self.push_settings();
                self.push_island();
            }
            "settings:toggleHomeTile" => {
                let id = val_str(&payload);
                let mut tiles = self.active_home_shortcuts();
                if let Some(pos) = tiles.iter().position(|x| x == &id) {
                    if tiles.len() > 1 {
                        tiles.remove(pos);
                    }
                } else if tiles.len() < 5 {
                    tiles.push(id);
                }
                self.store.s.home_tiles = tiles;
                self.store.save_settings();
                self.push_settings();
                self.push_island();
            }
            "settings:resetHomeTiles" => {
                self.store.s.home_tiles.clear();
                self.store.save_settings();
                self.push_settings();
                self.push_island();
            }
            "settings:toggleSystemEventsMaster" => {
                let on = val_bool(&payload, true);
                self.store.s.ev_volume = on;
                self.store.s.ev_brightness = on;
                self.store.s.ev_charging = on;
                self.store.s.ev_low_battery = on;
                self.store.s.ev_network = on;
                self.store.s.ev_bluetooth = on;
                self.store.s.ev_display = on;
                self.store.s.ev_mic = on;
                self.store.s.ev_clipboard = on;
                self.store.save_settings();
                self.push_settings();
            }
            "settings:setMutedCsv" => {
                let csv = val_str(&payload);
                self.store.s.notify_muted = csv
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                self.store.save_settings();
                self.push_settings();
            }
            "settings:toggleMuteApp" => {
                let app = val_str(&payload);
                if !app.is_empty() {
                    let low = app.to_ascii_lowercase();
                    if let Some(pos) = self
                        .store
                        .s
                        .notify_muted
                        .iter()
                        .position(|m| low.contains(&m.to_ascii_lowercase()))
                    {
                        self.store.s.notify_muted.remove(pos);
                    } else {
                        self.store.s.notify_muted.push(app);
                    }
                    self.store.save_settings();
                    self.push_settings();
                }
            }
            "settings:setHotkey" => {
                let id = payload
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let combo = payload
                    .get("combo")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if !id.is_empty() {
                    self.store.s.hotkeys.insert(id, combo);
                    if let Some(host) = &self.msg_host {
                        self.hotkeys.apply(host.hwnd, &self.store.s.hotkeys);
                    }
                    self.store.save_settings();
                    self.push_settings();
                }
            }
            "settings:resetHotkey" => {
                let id = val_str(&payload);
                if let Some(&(_, def_c, _)) = DEFAULT_HOTKEYS.iter().find(|&&(k, _, _)| k == id) {
                    self.store.s.hotkeys.insert(id, def_c.to_string());
                    if let Some(host) = &self.msg_host {
                        self.hotkeys.apply(host.hwnd, &self.store.s.hotkeys);
                    }
                    self.store.save_settings();
                    self.push_settings();
                }
            }
            "settings:resetAllHotkeys" => {
                for &(id, def_c, _) in DEFAULT_HOTKEYS {
                    self.store.s.hotkeys.insert(id.to_string(), def_c.to_string());
                }
                if let Some(host) = &self.msg_host {
                    self.hotkeys.apply(host.hwnd, &self.store.s.hotkeys);
                }
                self.store.save_settings();
                self.push_settings();
            }
            "settings:reindexApps" => {
                self.apps.reindex(self.sink.clone());
            }
            "settings:resetLaunchCounts" => {
                self.store.s.launch_counts.clear();
                self.store.save_settings();
            }
            "settings:openDataDir" => {
                let _ = Command::new("explorer.exe").arg(data_dir()).spawn();
            }
            "settings:openConfig" => self.open_config_file(),
            "settings:openUrl" => {
                let u = val_str(&payload);
                if !u.is_empty() {
                    shell_open(&u);
                }
            }
            "settings:restart" => {
                self.restart_app();
            }
            "settings:party" => {
                self.trigger_party();
            }

            _ => {}
        }
    }

    pub fn open_settings(&mut self, section: Option<&str>) {
        if let Some(sec) = section {
            let low = sec.to_ascii_lowercase();
            // Section keys are the ones in SettingsWindow.qml's sidebar; older names and the
            // words people use still lead to the right one.
            let norm = match low.as_str() {
                "island" | "position" => "size",
                "appearance" | "theme" => "look",
                "notifications" | "notify" => "events",
                "behavior" | "behaviour" | "clock" => "visibility",
                "motion" | "animation" | "mouse" => "mouse",
                "lyrics" | "music" => "media",
                "home" | "weather" => "pages",
                "timer" | "todo" | "shelf" => "tools",
                "wallpaper" | "wallpapers" => "launcher",
                "hotkeys" | "keys" => "shortcuts",
                "config" | "renderer" | "data" => "advanced",
                other => other,
            };
            self.settings_section = norm.to_string();
            if norm == "about" {
                if let Some(u) = &self.updater {
                    if !u.is_busy() {
                        u.check_async(false);
                    }
                }
            }
        }
        self.settings_open = true;
        self.push_settings();
        self.push_windows();
    }

}
