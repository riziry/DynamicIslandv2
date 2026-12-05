//! Timer page: countdowns, Focus sessions (focus / break cycles) and pausing.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn act_timer(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            // ================================================================
            // Timer
            // ================================================================
            "timer:adjust" => {
                let d = val_i64(&payload, 0) as i32;
                let step = if self.timer.setup_mins >= 60 {
                    d * 5
                } else {
                    d
                };
                self.timer.setup_mins = (self.timer.setup_mins + step).clamp(1, 600);
                self.store.s.timer_last_minutes = self.timer.setup_mins;
                self.store.save_settings();
                self.push_timer();
            }
            "timer:preset" => {
                let mins = val_i64(&payload, 5).clamp(1, 600) as i32;
                self.timer.setup_mins = mins;
                self.store.s.timer_last_minutes = mins;
                self.store.save_settings();
                self.start_timer_secs((mins as f64) * 60.0);
            }
            "timer:start" => {
                let secs = (self.timer.setup_mins as f64) * 60.0;
                self.start_timer_secs(secs);
            }
            "timer:pauseToggle" => {
                self.toggle_timer_pause();
            }
            "timer:addMin" => {
                if self.timer.running {
                    self.timer.rem_secs += 60.0;
                    self.timer.total_secs += 60.0;
                    self.push_timer();
                    self.push_island();
                }
            }
            "timer:mode" => {
                // payload "focus" | "timer": which setup the Timer page shows
                self.store.s.timer_focus_mode = val_str(&payload) == "focus";
                self.store.save_settings();
                self.push_timer();
            }
            "timer:focusAdjust" => {
                // { field: "focus" | "break" | "long" | "rounds", delta }
                let field = payload.get("field").and_then(|v| v.as_str()).unwrap_or("");
                let d = payload.get("delta").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let s = &mut self.store.s;
                match field {
                    "focus" => {
                        // 5-minute steps past 30 min, minutes below it
                        let step = if s.focus_mins + d.min(0) >= 30 { d * 5 } else { d };
                        s.focus_mins = (s.focus_mins + step).clamp(1, 180);
                    }
                    "break" => s.break_mins = (s.break_mins + d).clamp(1, 60),
                    "long" => {
                        let step = if s.long_break_mins + d.min(0) >= 10 { d * 5 } else { d };
                        s.long_break_mins = (s.long_break_mins + step).clamp(0, 90);
                    }
                    "rounds" => s.focus_rounds = (s.focus_rounds + d).clamp(1, 12),
                    _ => return,
                }
                self.store.save_settings();
                self.push_timer();
            }
            "timer:focusStart" => {
                self.start_focus_session();
            }
            "timer:skip" => {
                if self.timer.running && self.timer.focus.is_some() {
                    self.advance_focus(true);
                }
            }
            "timer:cancel" => {
                self.timer.focus = None;
                self.timer.running = false;
                self.timer.paused = false;
                self.timer.rem_secs = 0.0;
                self.push_timer();
                self.push_island();
            }

            _ => {}
        }
    }

    pub fn start_timer_secs(&mut self, secs: f64) {
        // a plain countdown (presets, the launcher, --ipc): ends any Focus session
        self.timer.focus = None;
        self.run_countdown(secs);
    }

    pub(crate) fn run_countdown(&mut self, secs: f64) {
        let s = secs.max(1.0);
        self.timer.total_secs = s;
        self.timer.rem_secs = s;
        self.timer.running = true;
        self.timer.paused = false;
        self.timer.last_tick = Instant::now();
        self.push_timer();
        self.push_island();
    }

    pub fn focus_phase_secs(&self, phase: FocusPhase) -> f64 {
        let s = &self.store.s;
        let mins = match phase {
            FocusPhase::Focus => s.focus_mins,
            FocusPhase::Break => s.break_mins,
            FocusPhase::LongBreak => s.long_break_mins,
        };
        (mins.max(1) as f64) * 60.0
    }

    pub fn start_focus_session(&mut self) {
        let rounds = self.store.s.focus_rounds.clamp(1, 12);
        self.timer.focus = Some(FocusSession {
            phase: FocusPhase::Focus,
            round: 1,
            rounds,
        });
        let secs = self.focus_phase_secs(FocusPhase::Focus);
        self.run_countdown(secs);
    }

    /// Moves a Focus session on to its next phase: its countdown ran out (`skipped` false: chime and
    /// tell the user) or Skip was pressed. Focus → break → focus … and after the last round a long
    /// break (unless it's set to 0), then the session is complete.
    pub fn advance_focus(&mut self, skipped: bool) {
        let Some(f) = self.timer.focus.clone() else {
            return;
        };
        let t = self.tokens();
        let Some(f_next) = f.next(self.store.s.long_break_mins > 0) else {
            let focused = f.rounds * self.store.s.focus_mins.max(1);
            self.timer.focus = None;
            self.timer.running = false;
            self.timer.paused = false;
            self.timer.rem_secs = 0.0;
            self.push_timer();
            self.push_island();
            if !skipped && self.store.s.timer_sound {
                play_chime_sound();
            }
            self.post_toast(ToastEvent {
                key: "focus-phase".into(),
                kind: "system".into(),
                priority: PRI_SYSTEM,
                queueable: true,
                duration_ms: 5200,
                glyph: "check".into(),
                accent: t.green.to_qml(),
                title: "Focus session complete".into(),
                subtitle: format!(
                    "{} round{} · {} of focus",
                    f.rounds,
                    if f.rounds == 1 { "" } else { "s" },
                    fmt_minutes(focused)
                ),
                body: String::new(),
                app_name: String::new(),
                value: 0.0,
                value_text: String::new(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: Instant::now(),
                remain_ms: 5200,
                click_action: ToastAction::None,
            });
            return;
        };
        let (phase, rounds, round) = (f_next.phase, f_next.rounds, f_next.round);
        self.timer.focus = Some(f_next);
        let secs = self.focus_phase_secs(phase);
        self.run_countdown(secs);
        if !skipped && !self.store.s.focus_auto_next {
            // waits at the start of the next phase for a click on Resume
            self.timer.paused = true;
            self.push_timer();
            self.push_island();
        }
        let accent = if phase == FocusPhase::Focus {
            t.orange.to_qml()
        } else {
            t.green.to_qml()
        };
        qt::emit_mini_ping(&accent);
        if skipped {
            return;
        }
        if self.store.s.timer_sound {
            play_chime_sound();
        }
        let mins = (secs / 60.0).round() as i32;
        let (glyph, title, subtitle) = match phase {
            FocusPhase::Focus => (
                "focus",
                format!("Back to focus · round {} of {}", round, rounds),
                format!("{} of focus", fmt_minutes(mins)),
            ),
            FocusPhase::Break => (
                "caffeine",
                "Time for a break".to_string(),
                format!("{} · round {} of {} done", fmt_minutes(mins), round, rounds),
            ),
            FocusPhase::LongBreak => (
                "caffeine",
                "Long break, well earned".to_string(),
                format!("{} · all {} rounds done", fmt_minutes(mins), rounds),
            ),
        };
        let subtitle = if self.store.s.focus_auto_next {
            subtitle
        } else {
            format!("{} · resume when ready", subtitle)
        };
        self.post_toast(ToastEvent {
            key: "focus-phase".into(),
            kind: "system".into(),
            priority: PRI_SYSTEM,
            queueable: true,
            duration_ms: 4200,
            glyph: glyph.into(),
            accent,
            title,
            subtitle,
            body: String::new(),
            app_name: String::new(),
            value: 0.0,
            value_text: String::new(),
            interactive_slider: String::new(),
            icon_url: String::new(),
            count: 1,
            started_at: Instant::now(),
            remain_ms: 4200,
            click_action: ToastAction::None,
        });
    }

    pub fn toggle_timer_pause(&mut self) {
        if !self.timer.running {
            return;
        }
        self.timer.paused = !self.timer.paused;
        self.timer.last_tick = Instant::now();
        self.push_timer();
        self.push_island();
    }

}
