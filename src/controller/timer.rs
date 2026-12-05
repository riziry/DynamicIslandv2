//! Timer state (countdowns and Focus sessions) and the Timer slice.

use super::*;

/// One phase of a Focus session (Timer page → Focus).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusPhase {
    Focus,
    Break,
    LongBreak,
}

impl FocusPhase {
    pub fn key(self) -> &'static str {
        match self {
            FocusPhase::Focus => "focus",
            FocusPhase::Break => "break",
            FocusPhase::LongBreak => "long",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            FocusPhase::Focus => "Focus",
            FocusPhase::Break => "Break",
            FocusPhase::LongBreak => "Long break",
        }
    }
}

/// A running Focus session: focus / short break rounds, then a long break. The countdown itself is
/// the ordinary `TimerState` countdown; this only says which phase it is.
#[derive(Clone, Debug)]
pub struct FocusSession {
    pub phase: FocusPhase,
    /// 1-based round being worked on (a break belongs to the round before it)
    pub round: i32,
    pub rounds: i32,
}

impl FocusSession {
    /// The phase after this one: focus → break → next round's focus …; the last focus is followed
    /// by the long break (if there is one), and after that the session is over (`None`).
    pub fn next(&self, long_break: bool) -> Option<FocusSession> {
        let (phase, round) = match self.phase {
            FocusPhase::Focus if self.round >= self.rounds => {
                if !long_break {
                    return None;
                }
                (FocusPhase::LongBreak, self.round)
            }
            FocusPhase::Focus => (FocusPhase::Break, self.round),
            FocusPhase::Break => (FocusPhase::Focus, self.round + 1),
            FocusPhase::LongBreak => return None,
        };
        Some(FocusSession {
            phase,
            round,
            rounds: self.rounds,
        })
    }
}

pub struct TimerState {
    pub running: bool,
    /// Set while the countdown is a phase of a Focus session.
    pub focus: Option<FocusSession>,
    pub paused: bool,
    pub total_secs: f64,
    pub rem_secs: f64,
    pub last_tick: Instant,
    pub setup_mins: i32,
}

impl TimerState {
    pub fn new(last_mins: i32) -> Self {
        Self {
            running: false,
            focus: None,
            paused: false,
            total_secs: 0.0,
            rem_secs: 0.0,
            last_tick: Instant::now(),
            setup_mins: last_mins.clamp(1, 600),
        }
    }

    /// When the countdown ends, on the wall clock. Each tick moves `last_tick` forward and
    /// `rem_secs` down by the same amount, so their sum is the same instant on every push. (Adding
    /// the remaining time rounded up to whole seconds to "now" instead shifted the result by up to
    /// a second from push to push: an end close to a minute boundary flickered 19:30 ↔ 19:29.)
    pub fn ends_at(&self) -> chrono::DateTime<Local> {
        let end = self.last_tick + Duration::from_secs_f64(self.rem_secs.max(0.0));
        let left = end.saturating_duration_since(Instant::now());
        Local::now() + chrono::Duration::from_std(left).unwrap_or_else(|_| chrono::Duration::zero())
    }
}


impl AppController {
    pub fn push_timer(&self) {
        let presets: Vec<Value> = self
            .store
            .s
            .timer_presets
            .split(',')
            .filter_map(|p| p.trim().parse::<i32>().ok())
            .filter(|&m| (1..=600).contains(&m))
            .take(6)
            .map(|m| {
                let lbl = if m % 60 == 0 && m >= 60 {
                    format!("{} h", m / 60)
                } else {
                    format!("{} min", m)
                };
                json!({ "mins": m, "label": lbl })
            })
            .collect();

        let setup_secs = (self.timer.setup_mins as f64) * 60.0;
        let setup_ends = (Local::now() + chrono::Duration::minutes(self.timer.setup_mins as i64))
            .format("Ends at %H:%M")
            .to_string();

        let run_ends = if self.timer.paused {
            "Tap resume to continue".to_string()
        } else {
            self.timer.ends_at().format("Ends at %H:%M").to_string()
        };
        let prog = if self.timer.total_secs > 0.0 {
            (1.0 - self.timer.rem_secs / self.timer.total_secs).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // just the time, for the timer bubble's hover capsule ("Ends" / "18:45")
        let ends_clock = if self.timer.running && !self.timer.paused {
            self.timer.ends_at().format("%H:%M").to_string()
        } else {
            String::new()
        };

        // Focus mode: the session as a list of phases (the setup preview strip, and the running
        // view's round dots), its length and when it would end if started now.
        let s = &self.store.s;
        let rounds = s.focus_rounds.clamp(1, 12);
        let mut plan: Vec<Value> = Vec::new();
        for r in 1..=rounds {
            plan.push(json!({ "phase": "focus", "mins": s.focus_mins, "round": r }));
            if r < rounds {
                plan.push(json!({ "phase": "break", "mins": s.break_mins, "round": r }));
            } else if s.long_break_mins > 0 {
                plan.push(json!({ "phase": "long", "mins": s.long_break_mins, "round": r }));
            }
        }
        let plan_mins: i32 = plan
            .iter()
            .map(|p| p["mins"].as_i64().unwrap_or(0) as i32)
            .sum();
        let focus_setup_ends = (Local::now() + chrono::Duration::minutes(plan_mins as i64))
            .format("Ends at %H:%M")
            .to_string();
        let (phase, round, session_rounds, phase_label) = match &self.timer.focus {
            Some(f) => (f.phase.key(), f.round, f.rounds, f.phase.label()),
            None => ("", 0, 0, ""),
        };
        // index of the running phase in `plan` (focus r → 2(r-1), its break → 2(r-1)+1)
        let plan_index = match &self.timer.focus {
            Some(f) => (f.round - 1) * 2 + if f.phase == FocusPhase::Focus { 0 } else { 1 },
            None => -1,
        };

        qt::set_slice(
            SliceId::Timer,
            &json!({
                "focusMode": s.timer_focus_mode,
                "focusMins": s.focus_mins,
                "breakMins": s.break_mins,
                "longBreakMins": s.long_break_mins,
                "focusRounds": rounds,
                "focusAutoNext": s.focus_auto_next,
                "focusPlan": plan,
                "focusPlanText": fmt_minutes(plan_mins),
                "focusSetupEnds": focus_setup_ends,
                "inSession": self.timer.focus.is_some(),
                "phase": phase,
                "phaseLabel": phase_label,
                "round": round,
                "rounds": session_rounds,
                "planIndex": plan_index,
                "running": self.timer.running,
                "paused": self.timer.paused,
                "endsClock": ends_clock,
                "setupMins": self.timer.setup_mins,
                "setupText": fmt_seconds(setup_secs),
                "setupEnds": setup_ends,
                "totalSecs": self.timer.total_secs,
                "totalText": fmt_seconds(self.timer.total_secs),
                "remSecs": self.timer.rem_secs,
                "remText": fmt_seconds(self.timer.rem_secs.ceil()),
                "runEnds": run_ends,
                "progress": prog,
                "presets": presets,
            }),
        );
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    // The same countdown described at different moments (as ticks leave it) must end at the same
    // wall-clock time, sub-second phase included: the "Ends" minute must not flicker.
    #[test]
    pub(crate) fn timer_ends_at_is_the_same_whenever_it_is_asked() {
        let end = Instant::now() + Duration::from_secs(1500);
        let mut t = TimerState::new(25);
        t.running = true;
        let mut ends = Vec::new();
        for ms_into_countdown in [0u64, 137, 700, 999, 1_000, 61_250, 899_999] {
            let rem = Duration::from_millis(1_500_000 - ms_into_countdown);
            t.last_tick = end - rem;
            t.rem_secs = rem.as_secs_f64();
            ends.push(t.ends_at());
        }
        for e in &ends {
            let off = (*e - ends[0]).num_milliseconds().abs();
            assert!(off < 25, "end moved by {off} ms");
        }
    }

    pub(crate) fn walk(rounds: i32, long_break: bool) -> Vec<(FocusPhase, i32)> {
        let mut s = FocusSession { phase: FocusPhase::Focus, round: 1, rounds };
        let mut seen = vec![(s.phase, s.round)];
        while let Some(n) = s.next(long_break) {
            seen.push((n.phase, n.round));
            s = n;
        }
        seen
    }

    #[test]
    pub(crate) fn focus_session_alternates_and_ends_with_a_long_break() {
        use FocusPhase::*;
        assert_eq!(
            walk(3, true),
            vec![(Focus, 1), (Break, 1), (Focus, 2), (Break, 2), (Focus, 3), (LongBreak, 3)]
        );
        // no long break: the last focus ends the session
        assert_eq!(walk(2, false), vec![(Focus, 1), (Break, 1), (Focus, 2)]);
        // a single round never gets a short break
        assert_eq!(walk(1, true), vec![(Focus, 1), (LongBreak, 1)]);
    }
}
