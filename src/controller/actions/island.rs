//! Island shell actions: hover, wheel, clicks, drops, Escape, OSD and the drop hint.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn act_island(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            // ================================================================
            // Island Shell, Hover, Wheel, Click, Drop, Escape
            // ================================================================
            "island:rect" => {
                let x = payload.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let y = payload.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let w = payload.get("w").and_then(|v| v.as_f64()).unwrap_or(200.0);
                let h = payload.get("h").and_then(|v| v.as_f64()).unwrap_or(40.0);
                self.interactive_rect_logical = (x, y, w, h);
            }
            "island:hover" => {
                self.hovered = val_bool(&payload, false);
            }
            "island:dragEnter" => {
                self.drag_files_active = true;
                let ai_images = val_bool(&payload, false);
                let keep_open = self.expanded
                    && self.overlay.is_empty()
                    && (self.current_page == "shelf" || (self.current_page == "ai" && ai_images));
                if !keep_open {
                    if self.expanded || !self.overlay.is_empty() {
                        self.collapse();
                    }
                    self.post_drop_hint();
                }
            }
            "island:dragLeave" => {
                self.drag_files_active = false;
                self.clear_drop_hint();
            }
            "island:hoverOpen" => {
                if self.drag_files_active {
                    return;
                }
                if self.store.s.hover_expand && !self.expanded && self.overlay.is_empty() {
                    let can_open = match &self.active_toast {
                        None => !self.want_mini() || self.mini_reveal,
                        Some(ev) => matches!(ev.kind.as_str(), "system" | "track" | "welcome"),
                    };
                    if can_open {
                        // a hover zone may name its page (the clock bubble opens Home)
                        let page = val_str(&payload);
                        self.expand(if page.is_empty() { None } else { Some(page.as_str()) }, false);
                    }
                }
            }
            // A click on something that stands for a page (the clock bubble → Home): open there, pinned
            "island:openPage" => {
                let page = val_str(&payload);
                if !page.is_empty() && !self.expanded && self.overlay.is_empty() {
                    self.expand(Some(page.as_str()), true);
                }
            }
            "island:leaveCollapse" => {
                if self.expanded && !self.pinned && self.overlay.is_empty() {
                    self.collapse();
                }
            }
            "island:pin" => {
                if self.expanded && !self.pinned {
                    self.pinned = true;
                    self.push_island();
                }
            }
            "island:click" => {
                if self.expanded || !self.overlay.is_empty() {
                    return;
                }
                if let Some(ev) = self.active_toast.clone() {
                    let act = ev.click_action.clone();
                    let urgent = ev.priority >= PRI_URGENT;
                    match act {
                        ToastAction::OpenPage(p) => {
                            self.dismiss_toast();
                            self.expand(Some(p), true);
                            return;
                        }
                        ToastAction::OpenApp { aumid, app } => {
                            self.dismiss_toast();
                            open_notification_app(
                                &aumid,
                                &app,
                                &self.apps.aumid_names,
                                std::process::id(),
                            );
                            return;
                        }
                        ToastAction::OpenSettings(sec) => {
                            self.dismiss_toast();
                            self.open_settings(Some(sec));
                            return;
                        }
                        ToastAction::StopAlarm => {
                            self.dismiss_toast();
                            return;
                        }
                        ToastAction::OpenConfig => {
                            self.dismiss_toast();
                            self.open_config_file();
                            return;
                        }
                        ToastAction::None => {
                            if urgent {
                                self.dismiss_toast();
                                return;
                            }
                        }
                    }
                }
                if self.want_mini() && !self.mini_reveal {
                    self.mini_reveal = true;
                    self.push_island();
                } else {
                    self.expand(None, true);
                }
            }
            "island:middleClick" => {
                if let Some(ms) = &self.media_svc {
                    ms.play_pause();
                }
            }
            "island:wheelVolume" => {
                if self.store.s.scroll_volume && !self.expanded && self.overlay.is_empty() {
                    let dir = val_i64(&payload, 0) as i32;
                    if dir != 0 {
                        if let Some(a) = &mut self.audio {
                            self.suppress_osd_until = now + Duration::from_millis(320);
                            a.step(dir);
                            let lv = a.level;
                            let mt = a.muted;
                            if self.store.s.ev_volume {
                                self.show_volume_osd(lv, mt);
                            }
                        }
                    }
                }
            }
            "island:collapse" => {
                self.collapse();
            }
            "island:escape" => {
                if self.overlay == "launcher" && !self.launcher_query.is_empty() {
                    self.launcher_query.clear();
                    self.launcher_sel = 0;
                    self.push_launcher();
                    self.push_island();
                    return;
                }
                if self.expanded && self.current_page == "games" && self.games.on_escape() {
                    self.push_games();
                    self.push_island();
                    return;
                }
                if self.expanded && self.current_page == "ai" {
                    if let Some(ai) = &mut self.ai {
                        if ai.busy {
                            ai.cancel();
                            self.ai_thinking = false;
                            self.ai_stream_buf.clear();
                            self.push_ai();
                            return;
                        }
                    }
                }
                self.collapse();
            }
            "island:spaceKey" => {
                if self.expanded {
                    if self.current_page == "timer" && self.timer.running {
                        self.toggle_timer_pause();
                    } else if let Some(ms) = &self.media_svc {
                        ms.play_pause();
                    }
                }
            }
            "island:dropFiles" => {
                self.drag_files_active = false;
                self.clear_drop_hint();
                let mut paths: Vec<String> = Vec::new();
                if let Some(arr) = payload.get("paths").and_then(|v| v.as_array()) {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            // file:///C:/My%20Files/a.png → C:\My Files\a.png (file://server/share → \\server\share)
                            let raw = if let Some(local) = s.strip_prefix("file:///") {
                                local.to_string()
                            } else if let Some(unc) = s.strip_prefix("file://") {
                                format!("//{}", unc)
                            } else {
                                s.to_string()
                            };
                            let decoded = urlencoding::decode(&raw)
                                .map(|c| c.into_owned())
                                .unwrap_or(raw);
                            let clean = decoded.replace('/', "\\");
                            if !clean.is_empty() {
                                paths.push(clean);
                            }
                        }
                    }
                }
                if paths.is_empty() {
                    return;
                }
                if self.expanded
                    && self.current_page == "ai"
                    && paths.iter().all(|p| is_image_file(p))
                {
                    for p in paths {
                        if self.ai_pending_images.len() >= 6 {
                            break;
                        }
                        if let Some(saved) = save_image_file(&p) {
                            self.ai_pending_images.push(saved);
                        }
                    }
                    self.push_ai();
                    return;
                }
                self.add_shelf_paths(&paths);
                self.shelf_on_next_open = true;
                self.expand(Some("shelf"), true);
            }
            "clipboard:suppressSelf" => {
                self.suppress_clip_until = now + Duration::from_millis(1200);
            }
            "event:dismiss" => {
                self.dismiss_toast();
            }
            "osd:drag" => {
                let kind = payload.get("kind").and_then(|v| v.as_str()).unwrap_or("");
                let frac = payload
                    .get("value")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.5)
                    .clamp(0.0, 1.0);
                self.suppress_osd_until = now + Duration::from_millis(350);
                if kind == "volume" {
                    if let Some(a) = &mut self.audio {
                        a.set_level(frac as f32);
                        let lv = a.level;
                        let mt = a.muted;
                        self.show_volume_osd(lv, mt);
                    }
                } else if kind == "brightness" {
                    let pct = (frac * 100.0).round() as i32;
                    if let Some(b) = &self.brightness {
                        b.set(pct);
                    }
                    self.show_brightness_osd(pct);
                }
            }

            _ => {}
        }
    }

    /// "Drop to add to Shelf" while files hover over the island; stays until drop or leave.
    pub(crate) fn post_drop_hint(&mut self) {
        if self.active_toast.as_ref().map(|t| t.kind == "drop").unwrap_or(false) {
            return;
        }
        let now = Instant::now();
        let accent = self.tokens().accent.to_qml();
        self.post_toast(ToastEvent {
            key: "drop".into(),
            kind: "drop".into(),
            priority: PRI_DROP,
            queueable: false,
            duration_ms: 60_000,
            glyph: "\u{E896}".into(),
            accent,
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
            remain_ms: 60_000,
            click_action: ToastAction::None,
        });
    }

    pub(crate) fn clear_drop_hint(&mut self) {
        if self.active_toast.as_ref().map(|t| t.kind == "drop").unwrap_or(false) {
            self.dismiss_toast();
        }
    }

}
