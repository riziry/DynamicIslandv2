//! Timer page: countdowns, Focus sessions (focus / break cycles) and pausing.

use super::*;

impl AppController {
    pub(super) fn act_timer(&mut self, action: &str, payload: Value) {
        match action {
            "timer:adjust" => {
                let mins = self.timer.adjust_setup(val_i64(&payload, 0) as i32);
                self.store.s.timer_last_minutes = mins;
                self.store.save_settings();
                self.push_timer();
            }
            "timer:preset" => {
                let mins = val_i64(&payload, 5).clamp(1, 600) as i32;
                self.timer.set_setup(mins);
                self.store.s.timer_last_minutes = mins;
                self.store.save_settings();
                self.start_timer_secs((mins as f64) * 60.0);
            }
            "timer:start" => {
                let secs = (self.timer.setup_mins() as f64) * 60.0;
                self.start_timer_secs(secs);
            }
            "timer:pauseToggle" => self.toggle_timer_pause(),
            "timer:addMin" => {
                if self.timer.add_minute() {
                    self.timer_changed();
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
            "timer:focusStart" => self.start_focus_session(),
            "timer:skip" => {
                if self.timer.in_session() {
                    self.advance_focus(true);
                }
            }
            "timer:cancel" => self.cancel_timer(),
            _ => {}
        }
    }
}
