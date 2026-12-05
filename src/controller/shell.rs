//! Opening and closing the island: expand / collapse, overlays, the welcome, party mode, and window topology.

use super::*;

impl AppController {
    pub fn expand(&mut self, page: Option<&str>, pin: bool) {
        // The To-do list lives in its floating window right now: asking for it (hotkey, IPC,
        // a Home tile) brings that window forward instead of opening a page the island doesn't have.
        if page == Some("todo") && self.store.s.todo_float {
            self.todo_float_ping = self.todo_float_ping.wrapping_add(1);
            self.push_windows();
            return;
        }
        if !self.expanded && self.overlay.is_empty() {
            unsafe {
                let fg = GetForegroundWindow();
                if !fg.0.is_null() && fg != self.island_hwnd {
                    self.prev_foreground = fg;
                }
            }
        }
        self.overlay.clear();
        self.active_toast = None;

        let chosen = if let Some(p) = page {
            p.to_string()
        } else if self.shelf_on_next_open && !self.store.s.shelf_items.is_empty() {
            self.shelf_on_next_open = false;
            "shelf".to_string()
        } else {
            match self.store.s.open_to {
                1 => "home".to_string(),
                2 => {
                    let lp = self.store.s.last_page.clone();
                    if ALL_PAGES.contains(&lp.as_str()) {
                        lp
                    } else {
                        "home".to_string()
                    }
                }
                _ => {
                    // The page of whatever has the pill, by the pill's own rule: music while it
                    // plays (a running timer then waits in its bubble, which opens the timer
                    // itself), else a running timer.
                    if self.music_active_on_pill(Instant::now()) {
                        "media".to_string()
                    } else if self.timer.running {
                        "timer".to_string()
                    } else {
                        "home".to_string()
                    }
                }
            }
        };

        // "open to last page" landing on a To-do that is floating: fall back to Home
        let chosen = if chosen == "todo" && self.store.s.todo_float {
            "home".to_string()
        } else {
            chosen
        };
        if chosen != "home" && self.store.s.hidden_pages.contains(&chosen) {
            self.transient_page = Some(chosen.clone());
        }
        let prev_page = self.current_page.clone();
        self.current_page = chosen.clone();
        self.store.s.last_page = chosen.clone();
        self.expanded = true;
        self.pinned = self.pinned || pin;

        if let Some(mh) = &mut self.mouse_hook {
            mh.set_active(true);
        }

        if prev_page == "games" && chosen != "games" {
            self.games.on_page_hidden();
        } else if chosen == "games" {
            self.games.on_page_shown();
            self.push_games();
        }
        if chosen == "system" {
            self.refresh_stats();
        }
        if chosen == "ai" {
            if let Some(ai) = &self.ai {
                let prov = self.store.s.ai_provider.clone();
                if !self.ai_models_cache.contains_key(&prov) {
                    ai.fetch_models(&prov, &self.store.s);
                }
            }
            self.push_ai();
        }

        self.push_active_event();
        self.push_island();

        if chosen == "ai" && pin {
            qt::emit_focus("ai");
        } else if chosen == "todo" && pin {
            qt::emit_focus("todo");
        }
    }

    pub fn collapse(&mut self) {
        if !self.expanded && self.overlay.is_empty() {
            return;
        }
        if self.current_page == "games" {
            self.games.on_page_hidden();
        }
        // a password the user revealed goes back to dots once the island closes
        if self.clips.hide_all() {
            self.publish_shelf();
        }
        self.expanded = false;
        self.pinned = false;
        self.overlay.clear();
        self.transient_page = None;
        if let Some(mh) = &mut self.mouse_hook {
            mh.set_active(false);
        }
        self.pop_next_queued_toast();
        self.push_active_event();
        self.push_island();

        if !self.prev_foreground.0.is_null() && !self.settings_open && !self.wizard_open {
            unsafe {
                let _ = SetForegroundWindow(self.prev_foreground);
            }
        }
    }

    pub fn open_overlay(&mut self, mode: &str) {
        if !self.expanded && self.overlay.is_empty() {
            unsafe {
                let fg = GetForegroundWindow();
                if !fg.0.is_null() && fg != self.island_hwnd {
                    self.prev_foreground = fg;
                }
            }
        }
        self.expanded = false;
        self.pinned = true;
        self.active_toast = None;
        self.overlay = mode.to_string();
        if let Some(mh) = &mut self.mouse_hook {
            mh.set_active(true);
        }
        if mode == "launcher" {
            self.launcher_query.clear();
            self.launcher_sel = 0;
            self.push_launcher();
            self.push_island();
            qt::emit_focus("launcher");
        } else if mode == "wallpaper" {
            self.refresh_local_wallpapers();
            let prov_mismatch = self
                .wall
                .online_items
                .first()
                .map(|w| w.provider.as_str() != self.store.s.online_provider.as_str())
                .unwrap_or(false);
            if self.wall.tab == "online"
                && (self.wall.online_items.is_empty() || prov_mismatch)
                && !self.wall.online_loading
            {
                self.load_online_wallpapers(true);
            }
            self.push_wallpapers();
            self.push_island();
        }
    }

    pub fn preview_welcome(&mut self) {
        let dt = Local::now();
        let hr = dt.hour();
        let (part, glyph, col) = match hr {
            5..=11 => ("morning", "\u{E706}", "#ff9f0a"),
            12..=17 => ("afternoon", "\u{E706}", "#ff6b35"),
            _ => (
                if hr >= 18 { "evening" } else { "night" },
                "\u{E708}",
                "#5e5ce6",
            ),
        };
        let uname = self.store.s.user_name.trim();
        let title = if !self.store.s.greeting_text.trim().is_empty() {
            self.store
                .s
                .greeting_text
                .replace("{name}", if uname.is_empty() { "friend" } else { uname })
        } else if uname.is_empty() {
            format!("Good {}", part)
        } else {
            format!("Good {}, {}", part, uname)
        };
        let open_n = self.store.todos.iter().filter(|t| !t.done).count();
        let sub = if open_n > 0 {
            format!(
                "{}  ·  {} open to-do{}",
                dt.format("%A, %B %-d"),
                open_n,
                if open_n == 1 { "" } else { "s" }
            )
        } else {
            dt.format("%A, %B %-d").to_string()
        };

        self.post_toast(ToastEvent {
            key: "welcome".into(),
            kind: "welcome".into(),
            priority: PRI_SYSTEM,
            queueable: true,
            duration_ms: 4500,
            glyph: glyph.into(),
            accent: col.into(),
            title,
            subtitle: sub,
            body: String::new(),
            app_name: String::new(),
            value: 0.0,
            value_text: String::new(),
            interactive_slider: String::new(),
            icon_url: String::new(),
            count: 1,
            started_at: Instant::now(),
            remain_ms: 4500,
            click_action: ToastAction::OpenPage("home"),
        });
    }

    pub fn trigger_party(&mut self) {
        let now = Instant::now();
        if self.party_until.map(|u| now < u).unwrap_or(false) {
            return;
        }
        self.party_until = Some(now + Duration::from_millis(4400));
        self.party_seed = self.party_seed.wrapping_add(1);
        if !self.store.s.easter_egg {
            self.store.s.easter_egg = true;
            self.store.save_settings();
            self.push_settings();
        }
        let uname = self.store.s.user_name.trim();
        let title = if uname.is_empty() {
            "You found the secret!".to_string()
        } else {
            format!("You found the secret, {}!", uname)
        };
        self.post_toast(ToastEvent {
            key: "party".into(),
            kind: "system".into(),
            priority: PRI_SYSTEM,
            queueable: true,
            duration_ms: 4200,
            glyph: "\u{E734}".into(),
            accent: RAINBOW[5].to_qml(),
            title,
            subtitle: "Thanks for exploring".into(),
            body: String::new(),
            app_name: String::new(),
            value: 0.0,
            value_text: String::new(),
            interactive_slider: String::new(),
            icon_url: String::new(),
            count: 1,
            started_at: now,
            remain_ms: 4200,
            click_action: ToastAction::None,
        });
        qt::emit_party(self.party_seed);
        self.push_island();
    }

    pub fn update_topology(&mut self) {
        if self.island_hwnd.0.is_null() {
            return;
        }
        let (mon, _work) = primary_monitor_rects();
        let dpr = unsafe { (GetDpiForWindow(self.island_hwnd) as f64 / 96.0).max(1.0) };
        let (ph, idle_w, act_w, _, _) = self.size_metrics();
        let scale = self.store.s.scale.clamp(0.6, 1.6);
        let half_w = ((idle_w.max(act_w) * 0.5 + 16.0) * scale * dpr).round() as i32;
        let cx = (mon.left + mon.right) / 2 + ((self.store.s.offset_x as f64) * dpr).round() as i32;
        let top_h = (((if self.store.s.style == 1 { 0.0 } else { 6.0 })
            + (self.store.s.offset_y.max(0) as f64)
            + ph
            + 6.0)
            * scale
            * dpr)
            .round() as i32;
        let zone = RECT {
            left: cx - half_w,
            top: mon.top,
            right: cx + half_w,
            bottom: mon.top + top_h,
        };
        let aux: Vec<HWND> = self.aux_hwnds.values().copied().collect();
        let (fs, overlap) = check_fullscreen_and_overlap(self.island_hwnd, &aux, zone);
        let eff_fs = self.fs_override.unwrap_or(fs);
        if eff_fs != self.fullscreen || overlap != self.window_overlap {
            self.fullscreen = eff_fs;
            self.window_overlap = overlap;
            self.push_island();
        }
    }

}
