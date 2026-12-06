//! The Island slice: what the closed pill and the open island show. It is the one view made of
//! nearly every subsystem (the pill picks between a toast, music, a timer and the clock; Home shows
//! the song, the timer, to-dos, weather …), so it's composed here from their read-only answers.

use super::*;
use crate::qt::SliceId;
use crate::features::pages::{label_glyph, HOME_SHORTCUT_CATALOG};
use crate::features::todos;
use crate::store::AppSettings;
use chrono::{Local, Timelike};
use serde_json::{json, Value};

/// The pill's sizes for the Size setting (logical px).
pub(super) struct PillMetrics {
    /// pill height
    pub ph: f64,
    /// idle (clock) and activity (music, timer) widths
    pub idle_w: f64,
    pub act_w: f64,
    /// a toast's "peek" size
    pub peek_w: f64,
    pub peek_h: f64,
}

pub(super) fn size_metrics(s: &AppSettings) -> PillMetrics {
    let (ph, idle_w, act_w, peek_w, peek_h) = match s.size {
        0 => (30.0, 112.0, 224.0, 320.0, 40.0),
        2 => (40.0, 150.0, 280.0, 370.0, 50.0),
        _ => (34.0, 128.0, 248.0, 340.0, 44.0),
    };
    PillMetrics { ph, idle_w, act_w, peek_w, peek_h }
}

/// The pill's clock text: "Sat 6 Dec  ·  7:42 PM", as the clock settings say.
fn pill_clock(s: &AppSettings, dt: &chrono::DateTime<Local>) -> String {
    let time_str = if !s.idle_clock {
        String::new()
    } else if s.clock_24h {
        dt.format(if s.clock_seconds { "%H:%M:%S" } else { "%H:%M" }).to_string()
    } else {
        dt.format(if s.clock_seconds { "%-I:%M:%S %p" } else { "%-I:%M %p" }).to_string()
    };
    let date_prefix = if s.idle_date { dt.format("%a %-d %b").to_string() } else { String::new() };
    match (!date_prefix.is_empty(), !time_str.is_empty()) {
        (true, true) => format!("{}  ·  {}", date_prefix, time_str),
        (true, false) => date_prefix,
        (false, true) => time_str,
        (false, false) => String::new(),
    }
}

/// A toast's size on the closed pill.
fn toast_size(ev: &crate::features::toasts::ToastEvent, m: &PillMetrics, k: f64) -> (f64, f64) {
    match ev.kind.as_str() {
        "osd" | "charging" => (m.peek_w, m.peek_h),
        "track" => ((m.peek_w + 46.0).min(430.0), m.peek_h + 14.0),
        "notify" => (420.0, if ev.body.chars().count() > 46 { 92.0 } else { 78.0 }),
        "welcome" => {
            // Fit the card to its text instead of a fixed 410 that left a wide empty tail.
            // Chrome: 15 margin + 44 icon + 13 gap + 18 margin + slack. Per-char widths lean
            // generous (16 px DemiBold title, 12 px subtitle) so a real name never gets elided.
            let title_w = ev.title.chars().count() as f64 * 8.8 * k;
            let sub_w = ev.subtitle.chars().count() as f64 * 6.6 * k;
            ((title_w.max(sub_w) + 100.0).ceil().clamp(250.0, 410.0), 76.0)
        }
        "drop" => (380.0, 116.0),
        _ => {
            // Title is 14 px DemiBold, subtitle 12 px regular: measure each line at its own size.
            // Chrome: 11 margin + 34 icon + 11 gap + 18 margin + slack.
            let title_w = ev.title.chars().count() as f64 * 7.8 * k;
            let sub_w = ev.subtitle.chars().count() as f64 * 6.6 * k;
            let est = (title_w.max(sub_w) + 84.0).ceil().clamp(m.peek_w - 30.0, 450.0);
            (est, m.peek_h + 12.0)
        }
    }
}

impl AppController {
    pub fn push_island(&self) {
        let now = Instant::now();
        let s = &self.store.s;
        let t = self.tokens();
        let m = size_metrics(s);
        // text runs wider in some fonts than the estimates below assume (Inter)
        let fk = crate::features::theme::text_width_factor(s);
        let ph = m.ph;
        let open = self.shell.is_open();
        let mini = self.in_tab();
        let music_on = self.music_has_pill(now);
        let dt = Local::now();
        let pill_clock = pill_clock(s, &dt);

        let closed_mode = if mini {
            "mini"
        } else if self.toasts.is_showing() {
            "event"
        } else if music_on {
            // music keeps the pill even while a timer runs: the timer moves to a bubble on the left
            // (with the timer bubble off, music_has_pill gives the pill to the timer instead)
            "media"
        } else if self.timer.running() {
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
            && !open;
        // A timer running under music: its own bubble, on the pill's left
        let timer_bubble = s.timer_bubble && self.timer.running() && closed_mode == "media" && !open;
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

        let hidden_fullscreen = self.presence.fullscreen() && !s.fullscreen_notch && !open;

        // Synced lyrics on the music pill: it widens once per song to fit its usual line (not per
        // line: a pill that changed width every few seconds would never sit still), between the
        // artwork (ph + 5 from the left) and the bars (48 from the right). Capped so the bubbles
        // still fit in the island window at large scales.
        let lyric_mode = closed_mode == "media" && self.lyrics_on_pill(now);
        let lyric_w = {
            let scale = s.scale.clamp(0.6, 1.6);
            let max_w = (800.0 / scale - 2.0 * (ph + 16.0)).min(460.0).max(m.act_w);
            (self.lyrics.text_width() * fk + ph + 59.0).ceil().clamp(m.act_w, max_w)
        };
        // Without a lyric line, the music pill shows the song and the artist between the artwork
        // and the bars, widening (up to a little past its usual size) to fit them; past that,
        // they're cut short with "…".
        let snap = self.media.snap();
        let track_on = closed_mode == "media" && !lyric_mode && s.pill_track_info
            && !snap.title.trim().is_empty();
        let track_w = if track_on {
            use crate::lyrics::est_width;
            let artist = snap.artist.trim();
            let text_w = est_width(snap.title.trim(), 12.0)
                + if artist.is_empty() { 0.0 } else { 8.0 + est_width(artist, 11.0) };
            (text_w * fk + ph + 59.0).ceil().clamp(m.act_w, m.act_w + 100.0)
        } else {
            m.act_w
        };
        let (lyric_text, lyric_dur) = if lyric_mode { self.lyrics.pill_text() } else { (String::new(), 0.0) };

        let (closed_w, closed_h) = match closed_mode {
            "mini" => {
                if self.presence.peek() {
                    (118.0, 11.0)
                } else {
                    (84.0, 8.0)
                }
            }
            "event" => self.toasts.active().map_or((m.idle_w, ph), |ev| toast_size(ev, &m, fk)),
            "media" => (if lyric_mode { lyric_w } else { track_w }, ph),
            "timer" => ((m.act_w * 0.78).round(), ph),
            "empty" => (60.0, 6.0),
            _ => {
                let shelf_extra = if s.shelf_items.is_empty() { 0.0 } else { 42.0 };
                let text_w = (pill_clock.chars().count() as f64) * 7.2 * fk + 40.0 + shelf_extra;
                (m.idle_w.max(text_w.ceil()), ph)
            }
        };

        // Privacy dots (camera green, microphone orange) at the pill's right end. The pill grows by
        // their width so nothing it shows has to move under them; the mini tab shows them beside
        // its handle, and an "empty" island wakes up as a small pill to show them.
        let (cam_on, mic_on) = self.privacy.dots(s.privacy_dots);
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
        let page = self.shell.page.as_str();
        let (target_w, target_h) = if self.shell.overlay == "launcher" {
            (568.0, self.launcher.overlay_height())
        } else if self.shell.overlay == "wallpaper" {
            (668.0, 480.0)
        } else if self.shell.expanded {
            let pw = match page {
                "ai" if self.ai.big() => 628.0,
                "games" => exp_base_w.max(444.0),
                _ => exp_base_w,
            };
            let page_h = match page {
                "home" => 222.0,
                "media" => 212.0,
                "ai" if self.ai.big() => 530.0,
                "ai" => 382.0,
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

        let attached = s.style == 1 || closed_mode == "mini" || self.presence.revealed();
        let top_gap = if closed_mode == "mini" {
            0.0
        } else if attached {
            (s.offset_y as f64).max(0.0)
        } else {
            6.0 + (s.offset_y as f64).max(0.0)
        };
        let corner_r = if closed_mode == "mini" {
            target_h * 0.5
        } else if !open && target_h <= ph + 30.0 {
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

        let page_items: Vec<Value> = self
            .ordered_pages(false)
            .iter()
            .map(|k| {
                let (lbl, glyph) = label_glyph(k);
                json!({ "key": k, "label": lbl, "glyph": glyph })
            })
            .collect();

        let wants_focus = !self.shell.overlay.is_empty()
            || (self.shell.expanded
                && (self.shell.pinned || matches!(page, "ai" | "todo" | "games")));

        qt::set_slice(
            SliceId::Island,
            &json!({
                "visible": !hidden_fullscreen && closed_mode != "empty",
                "closedMode": closed_mode,
                "expanded": self.shell.expanded,
                "pinned": self.shell.pinned,
                "overlay": self.shell.overlay,
                "currentPage": page,
                "pages": page_items,
                "aiBig": self.ai.big(),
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
                "miniPeek": self.presence.peek(),
                "pillClock": pill_clock,
                "clockBubble": clock_bubble,
                "timerBubble": timer_bubble,
                "bubbleHour": bubble_hour,
                "bubbleMinute": bubble_minute,
                "bubbleWeekday": bubble_weekday,
                "bubbleDay": bubble_day,
                "shelfCount": s.shelf_items.len(),
                // the song on the music pill, when no lyric line is there (Settings → Media)
                "pillTrack": {
                    "on": track_on,
                    "title": if track_on { snap.title.trim() } else { "" },
                    "artist": if track_on { snap.artist.trim() } else { "" },
                },
                "pillLyric": {
                    "on": lyric_mode,
                    // "" = between lines: the pill shows the title, dimmed
                    "text": lyric_text,
                    "title": self.media.snap().title,
                    "seq": self.lyrics.pill_seq(),
                    // seconds until the next line (a long line's one glide must end before it)
                    "dur": lyric_dur,
                },
                "privacy": {
                    "cam": cam_on,
                    "mic": mic_on,
                    "inset": privacy_inset,
                    "dotsOnly": dots_only,
                },
                "caffeine": self.toggles.caffeine(),
                "doNotDisturb": s.do_not_disturb,
                "partyActive": self.toggles.party_active(now),
                "partySeed": self.toggles.party_seed(),
                "wantsFocus": wants_focus,
                "battery": {
                    "noBattery": self.power.battery().no_battery,
                    "percent": self.power.battery().percent,
                    "charging": self.power.battery().ac_online,
                },
                "home": self.home_json(&dt, &t, now),
            }),
        );
    }

    /// Home: the greeting, the big clock, the "Now" card (timer, else the song, else to-dos), the
    /// shortcut tiles and the weather.
    fn home_json(&self, dt: &chrono::DateTime<Local>, t: &ThemeTokens, now: Instant) -> Value {
        let s = &self.store.s;
        let part = match dt.hour() {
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
        let now_card = if self.timer.running() {
            self.timer.now_card(t)
        } else if let Some(card) = self.media.now_card(now) {
            card
        } else {
            todos::now_card(&self.store.todos, t)
        };

        let open_todos = todos::open_count(&self.store.todos);
        let tiles: Vec<Value> = pages::home_shortcuts(s)
            .into_iter()
            .map(|id| {
                let (glyph, label) = match HOME_SHORTCUT_CATALOG.iter().find(|&&(k, _, _)| k == id) {
                    Some(&(_, glyph, label)) => (glyph, label.to_string()),
                    // one of your commands
                    None => match s.commands.get(&id) {
                        Some(line) => (pages::command_glyph(line), pages::command_label(&id)),
                        None => ("search", "Search".to_string()),
                    },
                };
                let caffeine = self.toggles.caffeine();
                let (badge, badge_kind, active) = match id.as_str() {
                    "caffeine" => (if caffeine { "On".to_string() } else { String::new() }, "orange", caffeine),
                    "timer" if self.timer.running() => (self.timer.badge(), "orange", true),
                    "todo" if open_todos > 0 => (open_todos.to_string(), "green", false),
                    "shelf" if !s.shelf_items.is_empty() => (s.shelf_items.len().to_string(), "accent", false),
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

        json!({
            "greeting": greet,
            "clock": dt.format(if s.clock_24h { "%H:%M" } else { "%-I:%M" }).to_string(),
            "ampm": if s.clock_24h { String::new() } else { dt.format("%p").to_string() },
            "date": dt.format("%A, %B %-d").to_string(),
            // for a header with little room (a wide font, the weather beside it)
            "dateShort": dt.format("%a, %b %-d").to_string(),
            "nowCard": now_card,
            "tiles": tiles,
            "weather": self.weather.home_json(&s.weather_city),
        })
    }
}
