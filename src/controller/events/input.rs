//! Input events: --ipc, hotkeys, Win-key bindings, clipboard changes, clicks outside the island, window topology.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn on_input_event(&mut self, ev: AppEvent) {
        let now = Instant::now();
        match ev {
            AppEvent::Ipc(parts) => self.handle_ipc(&parts),
            AppEvent::HotkeyPressed(id) => {
                if let Some(act) = self.hotkeys.id_to_action.get(&id).cloned() {
                    self.execute_hotkey_action(&act);
                }
            }
            AppEvent::BounceHotkey => {
                if let Some(wk) = &mut self.winkeys {
                    if let Some(act) = wk.take_bounce_pending() {
                        let open_launch = wk.execute(&act, self.island_hwnd, &self.store.s);
                        if open_launch {
                            self.open_overlay("launcher");
                        }
                    }
                }
            }
            AppEvent::WinKeyAction(act) => {
                if let Some(wk) = &mut self.winkeys {
                    let open_launch = wk.execute(&act, self.island_hwnd, &self.store.s);
                    if open_launch {
                        self.open_overlay("launcher");
                    }
                }
            }
            AppEvent::ClipboardUpdated => {
                // read once: the history and the "Copied" notification both use it
                let copied = crate::clipboard::read_text();
                // history first, whatever the notification setting. A password (marked private by
                // the app that copied it) is kept too, but only ever shown as dots until revealed.
                if self.store.s.clip_history {
                    if let Some((text, secret)) = &copied {
                        if self.clips.push(text.clone(), *secret, Local::now()) {
                            self.publish_shelf();
                        }
                    }
                }
                if self.store.s.ev_clipboard
                    && now >= self.suppress_clip_until
                    && now.saturating_duration_since(self.last_clip_at)
                        >= Duration::from_millis(160)
                {
                    self.last_clip_at = now;
                    let shown = match &copied {
                        Some((_, true)) => Some((
                            "Password copied".to_string(),
                            format!("{}  ·  hidden", crate::clipboard::MASK),
                        )),
                        Some((text, false)) => Some((
                            "Copied".to_string(),
                            crate::clipboard::summary(text, false, 48),
                        )),
                        None => read_clipboard_summary().map(|s| ("Copied".to_string(), s)),
                    };
                    if let Some((title, sub)) = shown {
                        let acc = self.tokens().accent.to_qml();
                        self.post_toast(ToastEvent {
                            key: "clip".into(),
                            kind: "system".into(),
                            priority: PRI_NOTIFICATION,
                            queueable: false,
                            duration_ms: 1800,
                            glyph: "\u{E8C8}".into(),
                            accent: acc,
                            title,
                            subtitle: sub,
                            body: String::new(),
                            app_name: String::new(),
                            value: 0.0,
                            value_text: String::new(),
                            interactive_slider: String::new(),
                            icon_url: String::new(),
                            count: 1,
                            started_at: now,
                            remain_ms: 1800,
                            click_action: ToastAction::None,
                        });
                    }
                }
            }
            AppEvent::OutsideMouseDown { x, y } => {
                if (self.expanded || !self.overlay.is_empty()) && !self.island_hwnd.0.is_null() {
                    unsafe {
                        // 1. If the click hit any window belonging to our own process
                        //    (IslandWindow when !WS_EX_TRANSPARENT, context menu, Settings, or Wizard),
                        //    it is NOT an outside click.
                        let hit_hwnd = WindowFromPoint(windows::Win32::Foundation::POINT { x, y });
                        if !hit_hwnd.0.is_null() {
                            let mut hit_pid = 0u32;
                            GetWindowThreadProcessId(hit_hwnd, Some(&mut hit_pid));
                            if hit_pid == std::process::id() {
                                return;
                            }
                        }

                        // 2. Also guard against rapid clicks while the island is morphing or resizing
                        //    between pages of different heights.
                        let mut wr = RECT::default();
                        if GetWindowRect(self.island_hwnd, &mut wr).is_ok() {
                            let dpr =
                                (GetDpiForWindow(self.island_hwnd) as f64 / 96.0).max(1.0);
                            let (ix, iy, iw, ih) = self.interactive_rect_logical;
                            let left = wr.left + ((ix - 14.0) * dpr) as i32;
                            let top = wr.top + ((iy - 14.0) * dpr) as i32;
                            let right = left + ((iw + 28.0) * dpr) as i32;
                            let bottom = top + ((ih + 42.0) * dpr) as i32;
                            if x < left || x > right || y < top || y > bottom {
                                self.collapse();
                            }
                        }
                    }
                }
            }
            AppEvent::WindowTopologyChanged => {
                self.update_topology();
            }
            _ => {}
        }
    }
}
