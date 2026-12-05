//! The Island slice (what the closed / open island shows) and the active event.

use super::*;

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
        qt::sync_tray(self.store.s.do_not_disturb, self.caffeine);
    }

    pub fn push_island(&self) {
        let now = Instant::now();
        let s = &self.store.s;
        let (ph, idle_w, act_w, peek_w, peek_h) = self.size_metrics();
        let mini = self.want_mini() && !self.mini_reveal;
        let music_on = self.music_active_on_pill(now);

        let dt = Local::now();
        let time_str = if !s.idle_clock {
            String::new()
        } else if s.clock_24h {
            if s.clock_seconds {
                dt.format("%H:%M:%S").to_string()
            } else {
                dt.format("%H:%M").to_string()
            }
        } else if s.clock_seconds {
            dt.format("%-I:%M:%S %p").to_string()
        } else {
            dt.format("%-I:%M %p").to_string()
        };
        let date_prefix = if s.idle_date {
            dt.format("%a %-d %b").to_string()
        } else {
            String::new()
        };
        let pill_clock = match (!date_prefix.is_empty(), !time_str.is_empty()) {
            (true, true) => format!("{}  ·  {}", date_prefix, time_str),
            (true, false) => date_prefix.clone(),
            (false, true) => time_str.clone(),
            (false, false) => String::new(),
        };

        let closed_mode = if mini {
            "mini"
        } else if self.active_toast.is_some() {
            "event"
        } else if music_on {
            // music keeps the pill even while a timer runs: the timer moves to a bubble on the left
            "media"
        } else if self.timer.running {
            "timer"
        } else if !s.show_when_idle {
            "empty"
        } else {
            "idle"
        };

        // While an activity (music, a timer) has the pill, the clock and date don't vanish: they move
        // to a small round bubble on its right (hours over minutes; hovered, it shows the date).
        // Parts sent separately so the bubble can stack them. No seconds, no AM/PM.
        let clock_bubble = s.clock_bubble
            && matches!(closed_mode, "media" | "timer")
            && (s.idle_clock || s.idle_date)
            && !self.expanded
            && self.overlay.is_empty();
        // A timer running under music: its own bubble, on the pill's left
        let timer_bubble = self.timer.running
            && closed_mode == "media"
            && !self.expanded
            && self.overlay.is_empty();
        let (bubble_hour, bubble_minute) = if s.idle_clock {
            (
                dt.format(if s.clock_24h { "%H" } else { "%-I" }).to_string(),
                dt.format("%M").to_string(),
            )
        } else {
            (String::new(), String::new())
        };
        let (bubble_weekday, bubble_day) = if s.idle_date {
            (dt.format("%a").to_string(), dt.format("%-d %b").to_string())
        } else {
            (String::new(), String::new())
        };

        let hidden_fullscreen =
            self.fullscreen && !s.fullscreen_notch && !self.expanded && self.overlay.is_empty();

        // Synced lyrics on the music pill: it widens once per song to fit its usual line (not per
        // line: a pill that changed width every few seconds would never sit still), between the
        // artwork (ph + 5 from the left) and the bars (48 from the right). Capped so the bubbles
        // still fit in the island window at large scales.
        let lyric_mode = closed_mode == "media" && self.lyrics_on_pill(now);
        let lyric_w = {
            let scale = s.scale.clamp(0.6, 1.6);
            let max_w = (800.0 / scale - 2.0 * (ph + 16.0)).min(460.0).max(act_w);
            (self.lyrics_text_w + ph + 59.0).ceil().clamp(act_w, max_w)
        };
        let (lyric_text, lyric_dur) = match (&self.lyrics, self.pill_lyric) {
            (Some(crate::lyrics::Lyrics::Synced(lines)), Some(i)) if lyric_mode => {
                match lines.get(i) {
                    Some(l) => (
                        l.text.clone(),
                        lines.get(i + 1).map_or(4.0, |n| (n.t - l.t).clamp(0.5, 30.0)),
                    ),
                    None => (String::new(), 0.0),
                }
            }
            _ => (String::new(), 0.0),
        };

        let (closed_w, closed_h) = match closed_mode {
            "mini" => {
                if self.mini_peek {
                    (118.0, 11.0)
                } else {
                    (84.0, 8.0)
                }
            }
            "event" => {
                if let Some(ev) = &self.active_toast {
                    match ev.kind.as_str() {
                        "osd" | "charging" => (peek_w, peek_h),
                        "track" => ((peek_w + 46.0).min(430.0), peek_h + 14.0),
                        "notify" => (
                            420.0,
                            if ev.body.chars().count() > 46 {
                                92.0
                            } else {
                                78.0
                            },
                        ),
                        "welcome" => {
                            // Fit the card to its text instead of a fixed 410 that left a wide
                            // empty tail. Chrome: 15 margin + 44 icon + 13 gap + 18 margin + slack.
                            // Per-char widths lean generous (16 px DemiBold title, 12 px subtitle)
                            // so a real name never gets elided by a short estimate.
                            let title_w = ev.title.chars().count() as f64 * 8.8;
                            let sub_w = ev.subtitle.chars().count() as f64 * 6.6;
                            let w = (title_w.max(sub_w) + 100.0).ceil().clamp(250.0, 410.0);
                            (w, 76.0)
                        }
                        "drop" => (380.0, 116.0),
                        _ => {
                            // Title is 14 px DemiBold, subtitle 12 px regular: measure each line at
                            // its own size (one 7.4 px/char for both over-sized long subtitles).
                            // Chrome: 11 margin + 34 icon + 11 gap + 18 margin + slack.
                            let title_w = ev.title.chars().count() as f64 * 7.8;
                            let sub_w = ev.subtitle.chars().count() as f64 * 6.6;
                            let est = (title_w.max(sub_w) + 84.0)
                                .ceil()
                                .clamp(peek_w - 30.0, 450.0);
                            (est, peek_h + 12.0)
                        }
                    }
                } else {
                    (idle_w, ph)
                }
            }
            "media" => (if lyric_mode { lyric_w } else { act_w }, ph),
            "timer" => ((act_w * 0.78).round(), ph),
            "empty" => (60.0, 6.0),
            _ => {
                let shelf_extra = if s.shelf_items.is_empty() { 0.0 } else { 42.0 };
                let text_w = (pill_clock.chars().count() as f64) * 7.2 + 40.0 + shelf_extra;
                (idle_w.max(text_w.ceil()), ph)
            }
        };

        // Privacy dots (camera green, microphone orange) at the pill's right end. The pill grows by
        // their width so nothing it shows has to move under them; the mini tab shows them beside
        // its handle, and an "empty" island wakes up as a small pill to show them.
        let (cam_on, mic_on) = match (&self.privacy, s.privacy_dots) {
            (Some(p), true) => (!p.camera.is_empty(), !p.mic.is_empty()),
            _ => (false, false),
        };
        let dots = cam_on as i32 + mic_on as i32;
        let privacy_inset = if dots > 0 && matches!(closed_mode, "idle" | "media" | "timer") {
            6.0 + 9.0 * dots as f64
        } else {
            0.0
        };
        // nothing else on the island ("show when idle" off): a small pill holding only the dots
        let dots_only = closed_mode == "empty" && dots > 0;
        let closed_mode = if dots_only { "idle" } else { closed_mode };
        let (closed_w, closed_h) = if dots_only {
            (30.0 + 9.0 * dots as f64, ph)
        } else {
            (closed_w + privacy_inset, closed_h)
        };

        let exp_base_w = if s.expanded_width == 420 {
            444.0
        } else {
            (s.expanded_width as f64).clamp(380.0, 580.0)
        };
        let (target_w, target_h) = if self.overlay == "launcher" {
            let h = if self.launcher_query.trim().is_empty() {
                452.0
            } else {
                let rows_h: f64 = self
                    .launcher_results
                    .iter()
                    .map(|r| if r.kind == "calc" { 54.0 } else { 46.0 })
                    .sum();
                (16.0 + 48.0 + 10.0 + rows_h + 16.0).clamp(146.0, 452.0)
            };
            (568.0, h)
        } else if self.overlay == "wallpaper" {
            (668.0, 480.0)
        } else if self.expanded {
            let pw = if self.current_page == "ai" && self.ai_big {
                628.0
            } else if self.current_page == "games" {
                exp_base_w.max(444.0)
            } else {
                exp_base_w
            };
            let page_h = match self.current_page.as_str() {
                "home" => 222.0,
                "media" => 212.0,
                "ai" => {
                    if self.ai_big {
                        530.0
                    } else {
                        382.0
                    }
                }
                "timer" => 228.0,
                "todo" => 270.0,
                "shelf" => 218.0,
                "system" => 252.0,
                "games" => self.games.height().max(216.0),
                _ => 222.0,
            };
            (pw, page_h + 40.0)
        } else {
            (closed_w, closed_h)
        };

        let attached = s.style == 1 || closed_mode == "mini" || self.mini_reveal;
        let top_gap = if closed_mode == "mini" {
            0.0
        } else if attached {
            (s.offset_y as f64).max(0.0)
        } else {
            6.0 + (s.offset_y as f64).max(0.0)
        };

        let corner_r = if closed_mode == "mini" {
            target_h * 0.5
        } else if !self.expanded && self.overlay.is_empty() && target_h <= ph + 30.0 {
            match s.shape {
                1 => (target_h * 0.5).min(12.0),
                2 => (target_h * 0.5).min(8.0),
                _ => target_h * 0.5,
            }
        } else {
            match s.shape {
                1 => 22.0,
                2 => 12.0,
                _ => 32.0,
            }
        };

        let ear_s = if closed_mode == "mini" {
            target_h.min(5.0)
        } else if attached {
            (target_h * 0.45).min(10.0)
        } else {
            0.0
        };

        let pages = self.ordered_pages(false);
        let page_items: Vec<Value> = pages
            .iter()
            .map(|k| {
                let (lbl, glyph) = match k.as_str() {
                    "home" => ("Home", "\u{E80F}"),
                    "media" => ("Media", "\u{E8D6}"),
                    "ai" => ("AI", "\u{E8BD}"),
                    "timer" => ("Timer", "\u{E916}"),
                    "todo" => ("To-do", "\u{E9D5}"),
                    "shelf" => ("Shelf", "\u{E8B7}"),
                    "system" => ("System", "\u{E9D9}"),
                    "games" => ("Games", "\u{E7FC}"),
                    _ => ("Home", "\u{E80F}"),
                };
                json!({ "key": k, "label": lbl, "glyph": glyph })
            })
            .collect();

        // Home greeting, clock & Now card
        let hr = dt.hour();
        let part = match hr {
            0..=4 => "night",
            5..=11 => "morning",
            12..=17 => "afternoon",
            _ => "evening",
        };
        let greet = if s.user_name.trim().is_empty() {
            format!("Good {}", part)
        } else {
            format!("Good {}, {}", part, s.user_name.trim())
        };
        let home_clock = if s.clock_24h {
            dt.format("%H:%M").to_string()
        } else {
            dt.format("%-I:%M").to_string()
        };
        let home_ampm = if s.clock_24h {
            String::new()
        } else {
            dt.format("%p").to_string()
        };
        let home_date = dt.format("%A, %B %-d").to_string();

        let open_todos: Vec<&crate::store::TodoItem> =
            self.store.todos.iter().filter(|t| !t.done).collect();

        let now_card = if self.timer.running {
            let prog = if self.timer.total_secs > 0.0 {
                (1.0 - self.timer.rem_secs / self.timer.total_secs).clamp(0.0, 1.0)
            } else {
                0.0
            };
            json!({
                "kind": "timer",
                "page": "timer",
                "glyph": match &self.timer.focus {
                    _ if self.timer.paused => "\u{E769}",
                    Some(f) if f.phase == FocusPhase::Focus => "focus",
                    Some(_) => "caffeine",
                    None => "\u{E916}",
                },
                "title": if self.timer.paused {
                    format!("{} · paused", fmt_seconds(self.timer.rem_secs.ceil()))
                } else {
                    format!("{} left", fmt_seconds(self.timer.rem_secs.ceil()))
                },
                "sub": match &self.timer.focus {
                    Some(f) if f.phase == FocusPhase::Focus => {
                        format!("Focus · round {} of {}", f.round, f.rounds)
                    }
                    Some(f) if f.phase == FocusPhase::Break => {
                        format!("Break · round {} of {} next", f.round + 1, f.rounds)
                    }
                    Some(_) => "Long break · session done".to_string(),
                    None => format!("Timer · {} total", fmt_seconds(self.timer.total_secs)),
                },
                "progress": prog,
                "showProgress": true,
                "artUrl": "",
                "barColor": if self.timer.focus.as_ref().is_some_and(|f| f.phase != FocusPhase::Focus) {
                    self.tokens().green.to_qml()
                } else {
                    self.tokens().orange.to_qml()
                },
                "quickAction": "timer:pauseToggle",
                "quickGlyph": if self.timer.paused { "play" } else { "pause" },
            })
        } else if self.media.has_session && self.media.has_media && !self.media.title.is_empty() {
            let pos = self.interpolated_media_pos(now);
            let prog = if self.media.duration_secs > 0.5 {
                (pos / self.media.duration_secs).clamp(0.0, 1.0)
            } else {
                0.0
            };
            json!({
                "kind": "media",
                "page": "media",
                "glyph": if self.media.playing { "\u{E768}" } else { "\u{E769}" },
                "title": self.media.title,
                "sub": format!(
                    "{}{}",
                    if self.media.playing { "Now playing" } else { "Paused" },
                    if self.media.artist.is_empty() { String::new() } else { format!(" · {}", self.media.artist) }
                ),
                "progress": prog,
                "showProgress": self.media.duration_secs > 0.5,
                "artUrl": if self.media.art.is_some() { format!("image://di/media_art?v={}", self.media_art_rev) } else { String::new() },
                "barColor": self.media.art_color.to_qml(),
                "quickAction": "media:playPause",
                "quickGlyph": if self.media.playing { "pause" } else { "play" },
            })
        } else {
            let n = open_todos.len();
            let (title, sub) = if let Some(first) = open_todos.first() {
                (
                    first.text.clone(),
                    if n > 1 {
                        format!("{} more to-do{}", n - 1, if n == 2 { "" } else { "s" })
                    } else {
                        "Last one on the list".to_string()
                    },
                )
            } else {
                (
                    "You're all caught up".to_string(),
                    "No to-dos · click to add one".to_string(),
                )
            };
            json!({
                "kind": "todo",
                "page": "todo",
                "glyph": "\u{E73E}",
                "title": title,
                "sub": sub,
                "progress": 0.0,
                "showProgress": false,
                "artUrl": "",
                "barColor": self.tokens().accent.to_qml(),
                "quickAction": "",
                "quickGlyph": "chevron-right",
            })
        };

        let home_tiles: Vec<Value> = self
            .active_home_shortcuts()
            .into_iter()
            .map(|id| {
                let (_, glyph, label) = HOME_SHORTCUT_CATALOG
                    .iter()
                    .find(|&&(k, _, _)| k == id)
                    .copied()
                    .unwrap_or(("search", "\u{E721}", "Search"));
                let (badge, badge_kind, active) = match id.as_str() {
                    "caffeine" => (
                        if self.caffeine {
                            "On".to_string()
                        } else {
                            String::new()
                        },
                        "orange",
                        self.caffeine,
                    ),
                    "timer" if self.timer.running => (
                        if self.timer.paused {
                            "II".to_string()
                        } else {
                            fmt_seconds(self.timer.rem_secs.ceil())
                        },
                        "orange",
                        true,
                    ),
                    "todo" if !open_todos.is_empty() => {
                        (open_todos.len().to_string(), "green", false)
                    }
                    "shelf" if !s.shelf_items.is_empty() => {
                        (s.shelf_items.len().to_string(), "accent", false)
                    }
                    _ => (String::new(), "accent", false),
                };
                json!({
                    "id": id,
                    "glyph": glyph,
                    "label": label,
                    "badge": badge,
                    "badgeKind": badge_kind,
                    "active": active,
                })
            })
            .collect();

        let wants_focus = !self.overlay.is_empty()
            || (self.expanded
                && (self.pinned
                    || matches!(
                        self.current_page.as_str(),
                        "ai" | "todo" | "games"
                    )));

        let party_active = self
            .party_until
            .map(|u| now < u)
            .unwrap_or(false);

        qt::set_slice(
            SliceId::Island,
            &json!({
                "visible": !hidden_fullscreen && closed_mode != "empty",
                "closedMode": closed_mode,
                "expanded": self.expanded,
                "pinned": self.pinned,
                "overlay": self.overlay,
                "currentPage": self.current_page,
                "pages": page_items,
                "aiBig": self.ai_big,
                "style": s.style,
                "shape": s.shape,
                "scale": s.scale.clamp(0.6, 1.6),
                "offsetX": s.offset_x,
                "offsetY": s.offset_y,
                "topGap": top_gap,
                "pillH": ph,
                "targetW": target_w,
                "targetH": target_h,
                "cornerR": corner_r,
                "earS": ear_s,
                "attached": attached,
                "miniPeek": self.mini_peek,
                "pillClock": pill_clock,
                "clockBubble": clock_bubble,
                "timerBubble": timer_bubble,
                "bubbleHour": bubble_hour,
                "bubbleMinute": bubble_minute,
                "bubbleWeekday": bubble_weekday,
                "bubbleDay": bubble_day,
                "shelfCount": s.shelf_items.len(),
                "pillLyric": {
                    "on": lyric_mode,
                    // "" = between lines: the pill shows the title, dimmed
                    "text": lyric_text,
                    "title": self.media.title,
                    "seq": self.pill_lyric_seq,
                    // seconds until the next line (a long line's one glide must end before it)
                    "dur": lyric_dur,
                },
                "privacy": {
                    "cam": cam_on,
                    "mic": mic_on,
                    "inset": privacy_inset,
                    "dotsOnly": dots_only,
                },
                "caffeine": self.caffeine,
                "doNotDisturb": s.do_not_disturb,
                "partyActive": party_active,
                "partySeed": self.party_seed,
                "wantsFocus": wants_focus,
                "battery": {
                    "noBattery": self.battery.no_battery,
                    "percent": self.battery.percent,
                    "charging": self.battery.ac_online,
                },
                "home": {
                    "greeting": greet,
                    "clock": home_clock,
                    "ampm": home_ampm,
                    "date": home_date,
                    "nowCard": now_card,
                    "tiles": home_tiles,
                    "weather": self.weather_json(),
                }
            }),
        );
    }

    pub fn push_active_event(&self) {
        if let Some(ev) = &self.active_toast {
            let now = Instant::now();
            let frac_left = if ev.duration_ms == 0 {
                1.0
            } else if self.hovered && self.store.s.pause_on_hover {
                (ev.remain_ms as f64 / ev.duration_ms as f64).clamp(0.0, 1.0)
            } else {
                let el = now.saturating_duration_since(ev.started_at).as_millis() as u64;
                let rem = ev.remain_ms.saturating_sub(el);
                (rem as f64 / ev.duration_ms as f64).clamp(0.0, 1.0)
            };
            qt::set_slice(
                SliceId::ActiveEvent,
                &json!({
                    "active": true,
                    "key": ev.key,
                    "kind": ev.kind,
                    "priority": ev.priority,
                    "glyph": ev.glyph,
                    "accent": ev.accent,
                    "title": ev.title,
                    "subtitle": ev.subtitle,
                    "body": ev.body,
                    "appName": ev.app_name,
                    "value": ev.value,
                    "valueText": ev.value_text,
                    "interactiveSlider": ev.interactive_slider,
                    "iconUrl": ev.icon_url,
                    "count": ev.count,
                    "durationMs": ev.duration_ms,
                    "fracLeft": frac_left,
                }),
            );
        } else {
            qt::set_slice(SliceId::ActiveEvent, &json!({ "active": false }));
        }
    }

}
