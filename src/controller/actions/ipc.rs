//! Full `--ipc` command handler (the same commands as v1, so existing scripts keep working) and the debug event simulator.

use super::*;

impl AppController {
    pub fn handle_ipc(&mut self, parts: &[String]) {
        let Some(cmd_raw) = parts.first() else { return };
        let cmd = cmd_raw.trim().to_ascii_lowercase();
        let arg1 = parts.get(1).map(|s| s.as_str()).unwrap_or("");
        let rest = if parts.len() > 1 {
            parts[1..].join(" ")
        } else {
            String::new()
        };

        match cmd.as_str() {
            "toggle" => self.execute_hotkey_action("toggle"),
            "expand" => {
                let p = if !arg1.is_empty() && ALL_PAGES.contains(&arg1) {
                    Some(arg1)
                } else {
                    None
                };
                self.expand(p, true);
            }
            "show" => {
                let p = if !arg1.is_empty() && ALL_PAGES.contains(&arg1) {
                    Some(arg1)
                } else {
                    None
                };
                self.expand(p, false);
            }
            "collapse" => self.collapse(),
            "dismiss" => self.dismiss_toast(),
            "page" => {
                if ALL_PAGES.contains(&arg1) {
                    self.expand(Some(arg1), true);
                }
            }
            "launcher" => {
                self.open_overlay("launcher");
                if !rest.is_empty() {
                    self.launcher_query = rest;
                    self.push_launcher();
                    self.push_island();
                }
            }
            "wallpaper" => {
                if arg1 == "online" || arg1 == "local" {
                    self.wall.tab = arg1.to_string();
                }
                self.open_overlay("wallpaper");
            }
            "wallsearch" => {
                self.wall.tab = "online".to_string();
                self.wall.online_query = rest;
                self.wall.online_loading = true;
                self.open_overlay("wallpaper");
                self.load_online_wallpapers(true);
            }
            "settings" => {
                self.open_settings(if arg1.is_empty() { None } else { Some(arg1) });
            }
            "settings-search" => {
                self.open_settings(None);
                qt::emit_settings_search(&rest);
            }
            "closesettings" => {
                self.settings_open = false;
                self.push_windows();
            }
            // Close the setup wizard without marking setup as done (like its "Skip" button would).
            "closesetup" => {
                self.wizard_open = false;
                self.push_windows();
            }
            "setup" => {
                let st = arg1.parse::<i32>().unwrap_or(0);
                self.open_wizard(st);
            }
            "caffeine" => {
                let on = match arg1 {
                    "on" | "1" | "true" => true,
                    "off" | "0" | "false" => false,
                    _ => !self.caffeine,
                };
                self.set_caffeine(on);
            }
            "timer" => match arg1 {
                "toggle" => self.toggle_timer_pause(),
                "focus" => self.start_focus_session(),
                "skip" => {
                    if self.timer.running && self.timer.focus.is_some() {
                        self.advance_focus(true);
                    }
                }
                // ends the running phase now, as if its countdown had run out (chime + toast)
                "next" => {
                    if self.timer.running && self.timer.focus.is_some() {
                        self.advance_focus(false);
                    }
                }
                "cancel" => {
                    self.timer.focus = None;
                    self.timer.running = false;
                    self.push_timer();
                    self.push_island();
                }
                other => {
                    if let Ok(secs) = other.parse::<f64>() {
                        self.start_timer_secs(secs);
                    }
                }
            },
            "todo" => {
                if !rest.trim().is_empty() {
                    self.dispatch_qml_action("todo:add", Value::String(rest));
                }
            }
            "todotoggle" => {
                if let Ok(idx) = arg1.parse::<i64>() {
                    self.dispatch_qml_action("todo:toggle", Value::from(idx));
                }
            }
            "todoclear" => self.dispatch_qml_action("todo:clearDone", Value::Null),
            "shelf" => {
                if arg1 == "clear" {
                    self.store.s.shelf_items.clear();
                    self.store.save_settings();
                    self.push_shelf();
                    self.push_island();
                } else if parts.len() > 1 {
                    self.add_shelf_paths(&parts[1..]);
                }
            }
            "ai" => match arg1 {
                "new" => self.dispatch_qml_action("ai:newChat", Value::Null),
                "send" if parts.len() > 2 => {
                    let msg = parts[2..].join(" ");
                    self.expand(Some("ai"), true);
                    self.dispatch_qml_action("ai:send", Value::String(msg));
                }
                "attach" if parts.len() > 2 => {
                    for f in &parts[2..] {
                        if let Some(saved) = save_image_file(f) {
                            self.ai_pending_images.push(saved);
                        }
                    }
                    self.expand(Some("ai"), true);
                    self.push_ai();
                }
                _ => self.expand(Some("ai"), true),
            },
            "game" => {
                self.expand(Some("games"), true);
                if !arg1.is_empty() {
                    self.games
                        .open_game(arg1, &self.sink, &mut self.store.s, Instant::now());
                    self.push_games();
                    self.push_island();
                }
            }
            // Run a game action as the UI would, e.g. `gameact blocks:drop`, `gameact merge:move:1`,
            // `gameact mines:cell:40 [right]`, `gameact sd:pad:5`.
            "gameact" => {
                if !arg1.is_empty() {
                    let right = parts.get(2).map(|s| s == "right").unwrap_or(false);
                    self.dispatch_qml_action("game:action", serde_json::json!({ "id": arg1, "right": right }));
                }
            }
            "theme" => {
                if !arg1.is_empty() {
                    self.store.s.palette = arg1.to_string();
                    self.store.save_settings();
                    self.push_theme();
                    self.push_settings();
                }
            }
            // `set <Field> <value>` (settings.json name) or `set <section:key> <value>` (config file name)
            "set" => {
                if parts.len() >= 3 {
                    let val = parts[2..].join(" ");
                    let (field, val) = match crate::config::settings_field(arg1, &val) {
                        Some(Ok(fv)) => fv,
                        Some(Err(e)) => {
                            log_write(&format!("ipc set {}: {}", arg1, e));
                            return;
                        }
                        None => (arg1.to_string(), val),
                    };
                    if self.store.s.set_by_name(&field, &val) {
                        self.store.save_settings();
                        let changed = [field.to_ascii_lowercase()];
                        self.after_settings_changed(&changed, Instant::now());
                    }
                }
            }
            // `config` reloads the config file now; `config open` opens it in an editor
            "config" => match arg1 {
                "open" | "edit" => self.open_config_file(),
                _ => self.reload_config(),
            },
            "event" => {
                let title = if arg1.is_empty() {
                    "Dynamic Island"
                } else {
                    arg1
                };
                let sub = parts.get(2).cloned().unwrap_or_default();
                let dur = self.store.s.system_ms.max(1500) as u64;
                let acc = self.tokens().accent.to_qml();
                self.post_toast(ToastEvent {
                    key: "ipc-event".into(),
                    kind: "system".into(),
                    priority: PRI_SYSTEM,
                    queueable: true,
                    duration_ms: dur,
                    glyph: "\u{E7E7}".into(),
                    accent: acc,
                    title: title.to_string(),
                    subtitle: sub,
                    body: String::new(),
                    app_name: String::new(),
                    value: 0.0,
                    value_text: String::new(),
                    interactive_slider: String::new(),
                    icon_url: String::new(),
                    count: 1,
                    started_at: Instant::now(),
                    remain_ms: dur,
                    click_action: ToastAction::None,
                });
            }
            // `snap <dir> [prefix]`: README screenshots of every visible window, alpha kept.
            // Only with DI_DEBUG=1, so a normal install never writes files on request.
            "snap" => {
                if crate::app_info::debug_enabled() && !arg1.is_empty() {
                    let prefix = parts.get(2).map(|s| s.as_str()).unwrap_or("");
                    qt::snap(arg1, prefix);
                }
            }
            "welcome" => self.preview_welcome(),
            "party" => self.trigger_party(),
            "simulate" => self.simulate_event(arg1),
            "fs" => {
                self.fs_override = match arg1 {
                    "on" => Some(true),
                    "off" => Some(false),
                    _ => None,
                };
                self.update_topology();
            }
            "minipeek" => {
                if arg1 != "off" {
                    self.mini_peek_hold_until = Some(Instant::now() + Duration::from_secs(4));
                } else {
                    self.mini_peek_hold_until = None;
                }
            }
            "miniping" => {
                qt::emit_mini_ping(&self.tokens().accent.to_qml());
            }
            "winkey" => {
                if !arg1.is_empty() {
                    if let Some(wk) = &mut self.winkeys {
                        if wk.execute(arg1, self.island_hwnd, &self.store.s) {
                            self.open_overlay("launcher");
                        }
                    }
                }
            }
            "update" => {
                if let Some(u) = &self.updater {
                    if arg1 == "install" {
                        u.install_async();
                    } else {
                        u.check_async(true);
                    }
                }
            }
            "quit" => {
                self.store.save_settings();
                self.store.save_todos();
                qt::quit_app();
            }
            _ => {}
        }
    }

    pub(crate) fn simulate_event(&mut self, kind: &str) {
        let now = Instant::now();
        let t = self.tokens();
        match kind {
            "volume" => self.show_volume_osd(0.68, false),
            "brightness" => self.show_brightness_osd(75),
            "charging" => self.post_toast(ToastEvent {
                key: "power".into(),
                kind: "charging".into(),
                priority: PRI_CHARGING,
                queueable: false,
                duration_ms: 3200,
                glyph: "\u{E945}".into(),
                accent: t.green.to_qml(),
                title: "Charging".into(),
                subtitle: String::new(),
                body: String::new(),
                app_name: String::new(),
                value: 0.72,
                value_text: "72%".into(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: now,
                remain_ms: 3200,
                click_action: ToastAction::None,
            }),
            "track" => self.post_toast(ToastEvent {
                key: "track".into(),
                kind: "track".into(),
                priority: PRI_TRACK,
                queueable: false,
                duration_ms: 3000,
                glyph: "\u{E8D6}".into(),
                accent: t.accent.to_qml(),
                title: "Midnight City".into(),
                subtitle: "M83".into(),
                body: String::new(),
                app_name: String::new(),
                value: 0.0,
                value_text: String::new(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: now,
                remain_ms: 3000,
                click_action: ToastAction::OpenPage("media"),
            }),
            "urgent" => self.post_toast(ToastEvent {
                key: "sim-urgent".into(),
                kind: "system".into(),
                priority: PRI_URGENT,
                queueable: true,
                duration_ms: 0,
                glyph: "\u{E850}".into(),
                accent: t.red.to_qml(),
                title: "Battery critical · 8%".into(),
                subtitle: "Plug in your charger now".into(),
                body: String::new(),
                app_name: String::new(),
                value: 0.0,
                value_text: String::new(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: now,
                remain_ms: 0,
                click_action: ToastAction::None,
            }),
            "notify" => self.post_toast(ToastEvent {
                key: "app:sim".into(),
                kind: "notify".into(),
                priority: PRI_NOTIFICATION,
                queueable: true,
                duration_ms: 5000,
                glyph: "\u{EA8F}".into(),
                accent: t.accent.to_qml(),
                title: "Alex".into(),
                subtitle: String::new(),
                body: "Are we still on for coffee at 4?".into(),
                app_name: "Discord".into(),
                value: 0.0,
                value_text: String::new(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: now,
                remain_ms: 5000,
                click_action: ToastAction::None,
            }),
            "drop" => self.post_toast(ToastEvent {
                key: "drop".into(),
                kind: "drop".into(),
                priority: PRI_DROP,
                queueable: false,
                duration_ms: 2800,
                glyph: "\u{E896}".into(),
                accent: t.accent.to_qml(),
                title: "Drop to add to Shelf".into(),
                subtitle: String::new(),
                body: String::new(),
                app_name: String::new(),
                value: 0.0,
                value_text: String::new(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: now,
                remain_ms: 2800,
                click_action: ToastAction::None,
            }),
            _ => {
                let _ = PRI_OSD;
                self.show_volume_osd(0.5, false);
            }
        }
    }
}
