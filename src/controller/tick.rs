//! The Qt event loop hooks: startup (on_ready), the adaptive tick (on_tick) and QML actions.

use super::*;

impl QtHandler for AppController {
    fn on_ready(&mut self) {
        crate::updater::cleanup_old();

        let host = WinMsgHost::create(self.sink.clone());
        let msg_hwnd = host.hwnd;
        self.msg_host = Some(host);

        self.audio = Some(AudioService::new(self.sink.clone()));
        self.brightness = Some(BrightnessService::new(self.sink.clone()));
        self.media_svc = Some(MediaService::new(self.sink.clone()));
        self.visualizer = Some(crate::services::visualizer::Visualizer::new());
        start_network_monitor(self.sink.clone());
        crate::services::privacy::start_privacy_monitor(self.sink.clone());
        self.bt_svc = Some(BluetoothService::new(self.sink.clone()));
        self.notify_svc = Some(NotifyService::new(self.sink.clone()));
        self.mouse_hook = Some(MouseOutsideHook::new(self.sink.clone()));
        self.topo_watcher = Some(WindowTopologyWatcher::new(self.sink.clone()));
        self.apps.reindex(self.sink.clone());
        self.ai = Some(AiService::new(self.sink.clone(), &self.store.s));

        let upd = Updater::new(self.sink.clone());
        if self.store.s.auto_check_updates {
            upd.check_async(true);
        }
        self.updater = Some(upd);

        if !msg_hwnd.0.is_null() {
            self.hotkeys.apply(msg_hwnd, &self.store.s.hotkeys);
            let mut wk = WinKeysManager::new(self.sink.clone());
            wk.apply(msg_hwnd, self.store.s.linux_win_keys);
            self.winkeys = Some(wk);
        }

        if !self.store.s.setup_done {
            self.wizard_open = true;
            self.wizard_step = 0;
        }

        // Caffeine was on when the app last ran: back on, quietly (no "Caffeine on" note at every
        // start). On this thread, like the toggle: Windows ties the request to the thread.
        if self.store.s.caffeine {
            self.caffeine = true;
            crate::services::power_sys::set_caffeine_execution_state(true);
        }

        self.start_config();
        self.push_all_slices();
    }

    fn on_tick(&mut self) {
        self.drain_events();
        let now = Instant::now();
        self.update_visualizer(now);

        // Startup greeting check after 600ms
        if !self.welcome_checked
            && now.saturating_duration_since(self.start_instant) >= Duration::from_millis(600)
        {
            self.welcome_checked = true;
            if !self.wizard_open {
                let boot_id = current_boot_id();
                let show_welcome = self.store.s.welcome
                    && (self.store.s.welcome_mode == 0
                        || self.store.s.last_welcome_boot != boot_id);
                if show_welcome {
                    self.store.s.last_welcome_boot = boot_id;
                    self.store.save_settings();
                    self.preview_welcome();
                } else if !self.silent_start {
                    let acc = self.tokens().accent.to_qml();
                    self.post_toast(ToastEvent {
                        key: "hello".into(),
                        kind: "system".into(),
                        priority: PRI_SYSTEM,
                        queueable: true,
                        duration_ms: 2600,
                        glyph: "\u{E945}".into(),
                        accent: acc,
                        title: "Dynamic Island is on".into(),
                        subtitle: "Click to open · right-click for menu".into(),
                        body: String::new(),
                        app_name: String::new(),
                        value: 0.0,
                        value_text: String::new(),
                        interactive_slider: String::new(),
                        icon_url: String::new(),
                        count: 1,
                        started_at: now,
                        remain_ms: 2600,
                        click_action: ToastAction::OpenPage("home"),
                    });
                }
            }
        }

        // Active toast expiration & pause-on-hover
        let mut expired = false;
        if let Some(ev) = &mut self.active_toast {
            if ev.duration_ms > 0 {
                if self.hovered && self.store.s.pause_on_hover {
                    let el = now.saturating_duration_since(ev.started_at).as_millis() as u64;
                    ev.remain_ms = ev.remain_ms.saturating_sub(el).max(900);
                    ev.started_at = now;
                } else {
                    let el = now.saturating_duration_since(ev.started_at).as_millis() as u64;
                    if el >= ev.remain_ms {
                        expired = true;
                    }
                }
            }
        }
        if expired {
            self.dismiss_toast();
        } else if self
            .active_toast
            .as_ref()
            .map(|e| e.kind == "notify")
            .unwrap_or(false)
        {
            self.push_active_event();
        }

        if self.settings_save_due.map(|d| now >= d).unwrap_or(false) {
            self.settings_save_due = None;
            self.store.save_settings();
        }

        // Party end check
        if let Some(until) = self.party_until {
            if now >= until {
                self.party_until = None;
                self.push_island();
            }
        }

        // Mini tab approach peek & dwell reveal
        if self.want_mini() && !self.island_hwnd.0.is_null() {
            let hold_peek = self
                .mini_peek_hold_until
                .map(|u| now < u)
                .unwrap_or(false);
            unsafe {
                let mut pt = windows::Win32::Foundation::POINT::default();
                if GetCursorPos(&mut pt).is_ok() {
                    let (mon, _) = primary_monitor_rects();
                    let dpr = (GetDpiForWindow(self.island_hwnd) as f64 / 96.0).max(1.0);
                    let sc = self.store.s.scale.clamp(0.6, 1.6);
                    let cx = (mon.left + mon.right) / 2
                        + ((self.store.s.offset_x as f64) * dpr).round() as i32;
                    let dx = (pt.x - cx).abs() as f64;
                    let dy = (pt.y - mon.top).max(0) as f64;
                    let near = hold_peek || (dx < 150.0 * sc * dpr && dy < 44.0 * dpr);
                    let over_tab = dx < (if self.mini_peek { 72.0 } else { 60.0 }) * sc * dpr
                        && dy < (if self.mini_peek { 14.0 } else { 10.0 }) * dpr;

                    let mut changed = false;
                    if near != self.mini_peek {
                        self.mini_peek = near;
                        changed = true;
                    }
                    if over_tab {
                        let since = *self.mini_dwell_since.get_or_insert(now);
                        if !self.mini_reveal
                            && now.saturating_duration_since(since) >= Duration::from_millis(160)
                        {
                            self.mini_reveal = true;
                            changed = true;
                        }
                    } else {
                        self.mini_dwell_since = None;
                        if self.mini_reveal && !near && !self.hovered {
                            self.mini_reveal = false;
                            changed = true;
                        }
                    }
                    if changed {
                        self.push_island();
                    }
                }
            }
        } else if self.mini_peek || self.mini_reveal {
            self.mini_peek = false;
            self.mini_reveal = false;
        }

        self.maybe_fetch_weather(now);
        self.maybe_fetch_lyrics(now);
        self.update_pill_lyric(now);

        // Countdown Timer
        if self.timer.running && !self.timer.paused {
            let dt = now
                .saturating_duration_since(self.timer.last_tick)
                .as_secs_f64();
            self.timer.last_tick = now;
            self.timer.rem_secs -= dt;
            if self.timer.rem_secs <= 0.0 && self.timer.focus.is_some() {
                // a Focus phase ended: the session moves on by itself
                self.advance_focus(false);
            } else if self.timer.rem_secs <= 0.0 {
                self.timer.running = false;
                self.timer.rem_secs = 0.0;
                if self.store.s.timer_sound {
                    play_alarm_sound();
                }
                qt::emit_shake();
                let orange = self.tokens().orange.to_qml();
                self.post_toast(ToastEvent {
                    key: "timer-done".into(),
                    kind: "system".into(),
                    priority: PRI_URGENT,
                    queueable: true,
                    duration_ms: 0,
                    glyph: "\u{E916}".into(),
                    accent: orange,
                    title: "Time's up!".into(),
                    subtitle: format!(
                        "{} timer finished · click to dismiss",
                        fmt_seconds(self.timer.total_secs)
                    ),
                    body: String::new(),
                    app_name: String::new(),
                    value: 0.0,
                    value_text: String::new(),
                    interactive_slider: String::new(),
                    icon_url: String::new(),
                    count: 1,
                    started_at: now,
                    remain_ms: 0,
                    click_action: ToastAction::StopAlarm,
                });
                self.push_timer();
                self.push_island();
            } else {
                // Push when the shown second changes, and at most ~4×/s for the ring (which eases
                // between updates on its own); every 50 ms tick was 20 full pushes a second.
                let sec = self.timer.rem_secs.ceil() as i64;
                if sec != self.timer_shown_sec
                    || now.saturating_duration_since(self.timer_pushed_at) >= Duration::from_millis(250)
                {
                    self.timer_shown_sec = sec;
                    self.timer_pushed_at = now;
                    self.push_timer();
                    if !self.expanded || self.current_page == "home" {
                        self.push_island();
                    }
                }
            }
        } else {
            self.timer.last_tick = now;
        }

        // Media timeline interpolation while Media or Home page is visible
        if self.media.playing && self.expanded {
            if self.current_page == "media" {
                self.push_media();
            } else if self.current_page == "home"
                && now.saturating_duration_since(self.last_home_media_push) >= Duration::from_millis(250)
            {
                self.last_home_media_push = now;
                self.push_island();
            }
        }

        // Games tick
        if self.expanded && self.current_page == "games" {
            let prev_best_b = self.store.s.game_best.get("blocks").copied().unwrap_or(0);
            if self.games.tick(now, &mut self.store.s) {
                if self.store.s.game_best.get("blocks").copied().unwrap_or(0) != prev_best_b {
                    self.store.save_settings();
                }
                self.push_games();
            } else if matches!(
                self.games.active_game.as_deref(),
                Some("sudoku") | Some("mines")
            ) {
                self.push_games();
            }
        }
        // Tick fast only while something time-sensitive is on screen; a quiet closed island ticks at
        // 5 Hz (service events still wake the controller immediately).
        let want_tick = if self.expanded && self.current_page == "games" && self.games.needs_fast_tick() {
            16
        } else if self.expanded
            || !self.overlay.is_empty()
            || self.active_toast.is_some()
            || self.want_mini()
            || self.mini_peek
            || self.mini_reveal
            || self.hovered
            || self.party_until.is_some()
            || self.drag_files_active
        {
            50
        } else if self.lyrics_on_pill(now) {
            // the pill follows the singing: a line change lands within 0.1 s
            100
        } else {
            200
        };
        if want_tick != self.tick_ms {
            self.tick_ms = want_tick;
            qt::set_tick_ms(want_tick);
        }

        // A pause's grace is over: hand the pill back (otherwise it would wait for the next minute
        // push of the clock to notice)
        if let Some(at) = self.media_paused_at {
            if now.saturating_duration_since(at) >= MEDIA_PAUSE_GRACE {
                self.media_paused_at = None;
                self.push_island();
            }
        }

        // Clock string check (1s granularity)
        let clk_key = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        if clk_key != self.last_clock_str {
            let prev_min = self.last_clock_str.get(..16).unwrap_or("").to_string();
            let cur_min = clk_key.get(..16).unwrap_or("").to_string();
            self.last_clock_str = clk_key;
            if self.store.s.clock_seconds || prev_min != cur_min {
                self.push_island();
            }
        }

        // System stats every 1500ms. While the System page is open: full refresh + push. Otherwise
        // only the cheap counters, so the 60 s CPU chart is already populated when the page opens.
        if now.saturating_duration_since(self.last_stats_at) >= Duration::from_millis(1500) {
            self.last_stats_at = now;
            if self.expanded && self.current_page == "system" {
                self.refresh_stats();
            } else {
                self.sys_stats.sample_sync();
            }
        }

        // Battery poll every 25s
        if now.saturating_duration_since(self.last_batt_at) >= Duration::from_secs(25) {
            self.last_batt_at = now;
            self.check_battery_events(false);
        }

        // Fullscreen / overlap fallback poll every 3s
        if now.saturating_duration_since(self.last_fs_at) >= Duration::from_secs(3) {
            self.last_fs_at = now;
            self.update_topology();
        }
    }

    fn on_action(&mut self, action: &str, payload: Value) {
        self.dispatch_qml_action(action, payload);
    }

    fn on_island_hwnd(&mut self, hwnd: HWND) {
        self.island_hwnd = hwnd;
        self.update_topology();
    }

    fn on_aux_hwnd(&mut self, kind: &str, hwnd: HWND) {
        if hwnd.0.is_null() {
            self.aux_hwnds.remove(kind);
        } else {
            self.aux_hwnds.insert(kind.to_string(), hwnd);
        }
    }
}
