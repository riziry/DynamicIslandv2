//! The Timer page: a countdown, and Focus sessions (focus / break rounds riding on that countdown).
//!
//! Owns the countdown, the session and the push throttle. Lengths come from the settings; what a
//! finished countdown or a phase change should show (toasts, a chime) goes back to the caller.

use crate::features::toasts::{ToastAction, ToastEvent, PRI_SYSTEM, PRI_URGENT};
use crate::physics::fmt_seconds;
use crate::store::AppSettings;
use crate::theme::ThemeTokens;
use chrono::Local;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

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
    /// Its length in seconds, from the settings (at least a minute).
    pub fn secs(self, s: &AppSettings) -> f64 {
        let mins = match self {
            FocusPhase::Focus => s.focus_mins,
            FocusPhase::Break => s.break_mins,
            FocusPhase::LongBreak => s.long_break_mins,
        };
        (mins.max(1) as f64) * 60.0
    }
}

/// A running Focus session: focus / short break rounds, then a long break. The countdown itself is
/// the ordinary timer countdown; this only says which phase it is.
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
        Some(FocusSession { phase, round, rounds: self.rounds })
    }
}

/// What a tick did to the countdown.
#[derive(Debug, PartialEq, Eq)]
pub enum TimerTick {
    Quiet,
    /// the shown second changed (or the ring wants a fresh value): re-publish
    Show,
    /// a plain countdown ran out
    Finished,
    /// a Focus phase ran out (the session moves on: `advance`)
    PhaseEnded,
}

/// What moving a Focus session on did.
pub enum FocusStep {
    /// there was no session
    NoSession,
    /// the last phase is over
    Complete { rounds: i32, focused_mins: i32 },
    /// the next phase has started (paused, waiting for Resume, if Settings says so)
    Next { phase: FocusPhase, round: i32, rounds: i32, secs: f64 },
}

pub struct Timer {
    running: bool,
    /// Set while the countdown is a phase of a Focus session.
    focus: Option<FocusSession>,
    paused: bool,
    total_secs: f64,
    rem_secs: f64,
    last_tick: Instant,
    setup_mins: i32,
    /// push throttle: the whole second last shown and when the timer was last pushed
    shown_sec: i64,
    pushed_at: Instant,
}

impl Timer {
    pub fn new(last_mins: i32) -> Self {
        Self {
            running: false,
            focus: None,
            paused: false,
            total_secs: 0.0,
            rem_secs: 0.0,
            last_tick: Instant::now(),
            setup_mins: last_mins.clamp(1, 600),
            shown_sec: -1,
            pushed_at: Instant::now(),
        }
    }

    pub fn running(&self) -> bool {
        self.running
    }
    pub fn paused(&self) -> bool {
        self.paused
    }
    pub fn focus(&self) -> Option<&FocusSession> {
        self.focus.as_ref()
    }
    /// A Focus session's countdown is running (Skip / Next apply).
    pub fn in_session(&self) -> bool {
        self.running && self.focus.is_some()
    }
    pub fn setup_mins(&self) -> i32 {
        self.setup_mins
    }
    pub fn total_secs(&self) -> f64 {
        self.total_secs
    }
    /// "4:59" left (whole seconds, rounded up)
    pub fn remaining_text(&self) -> String {
        fmt_seconds(self.rem_secs.ceil())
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

    fn progress(&self) -> f64 {
        if self.total_secs > 0.0 {
            (1.0 - self.rem_secs / self.total_secs).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The setup's − / + (and wheel): minutes below an hour, 5-minute steps above. Returns the
    /// new length (remembered in the settings by the caller).
    pub fn adjust_setup(&mut self, delta: i32) -> i32 {
        let step = if self.setup_mins >= 60 { delta * 5 } else { delta };
        self.setup_mins = (self.setup_mins + step).clamp(1, 600);
        self.setup_mins
    }

    pub fn set_setup(&mut self, mins: i32) {
        self.setup_mins = mins.clamp(1, 600);
    }

    /// A plain countdown (presets, the launcher, `--ipc timer`): ends any Focus session.
    pub fn start(&mut self, secs: f64) {
        self.focus = None;
        self.run(secs);
    }

    fn run(&mut self, secs: f64) {
        let s = secs.max(1.0);
        self.total_secs = s;
        self.rem_secs = s;
        self.running = true;
        self.paused = false;
        self.last_tick = Instant::now();
    }

    pub fn start_focus(&mut self, s: &AppSettings) {
        let rounds = s.focus_rounds.clamp(1, 12);
        self.focus = Some(FocusSession { phase: FocusPhase::Focus, round: 1, rounds });
        self.run(FocusPhase::Focus.secs(s));
    }

    /// Pause / resume. False when nothing is running.
    pub fn toggle_pause(&mut self) -> bool {
        if !self.running {
            return false;
        }
        self.paused = !self.paused;
        self.last_tick = Instant::now();
        true
    }

    /// +1 min on a running countdown. False when nothing is running.
    pub fn add_minute(&mut self) -> bool {
        if !self.running {
            return false;
        }
        self.rem_secs += 60.0;
        self.total_secs += 60.0;
        true
    }

    pub fn cancel(&mut self) {
        self.focus = None;
        self.running = false;
        self.paused = false;
        self.rem_secs = 0.0;
    }

    /// Counts down. Pushes are throttled: when the shown second changes, and at most ~4×/s for the
    /// ring (which eases between updates on its own); every 50 ms tick was 20 full pushes a second.
    pub fn tick(&mut self, now: Instant) -> TimerTick {
        if !self.running || self.paused {
            self.last_tick = now;
            return TimerTick::Quiet;
        }
        let dt = now.saturating_duration_since(self.last_tick).as_secs_f64();
        self.last_tick = now;
        self.rem_secs -= dt;
        if self.rem_secs <= 0.0 && self.focus.is_some() {
            return TimerTick::PhaseEnded;
        }
        if self.rem_secs <= 0.0 {
            self.running = false;
            self.rem_secs = 0.0;
            return TimerTick::Finished;
        }
        let sec = self.rem_secs.ceil() as i64;
        if sec != self.shown_sec
            || now.saturating_duration_since(self.pushed_at) >= Duration::from_millis(250)
        {
            self.shown_sec = sec;
            self.pushed_at = now;
            return TimerTick::Show;
        }
        TimerTick::Quiet
    }

    /// Moves a Focus session on to its next phase: its countdown ran out (`skipped` false) or Skip
    /// was pressed. Focus → break → focus … and after the last round a long break (unless it's set
    /// to 0), then the session is complete. Without "start the next phase by itself" a phase that
    /// ran out waits, paused, at the start of the next one.
    pub fn advance(&mut self, skipped: bool, s: &AppSettings) -> FocusStep {
        let Some(f) = self.focus.clone() else {
            return FocusStep::NoSession;
        };
        let Some(next) = f.next(s.long_break_mins > 0) else {
            self.cancel();
            return FocusStep::Complete {
                rounds: f.rounds,
                focused_mins: f.rounds * s.focus_mins.max(1),
            };
        };
        let (phase, round, rounds) = (next.phase, next.round, next.rounds);
        self.focus = Some(next);
        let secs = phase.secs(s);
        self.run(secs);
        if !skipped && !s.focus_auto_next {
            self.paused = true;
        }
        FocusStep::Next { phase, round, rounds, secs }
    }

    /// The Timer slice.
    pub fn slice(&self, s: &AppSettings) -> Value {
        let presets: Vec<Value> = s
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

        let setup_secs = (self.setup_mins as f64) * 60.0;
        let setup_ends = (Local::now() + chrono::Duration::minutes(self.setup_mins as i64))
            .format("Ends at %H:%M")
            .to_string();
        let run_ends = if self.paused {
            "Tap resume to continue".to_string()
        } else {
            self.ends_at().format("Ends at %H:%M").to_string()
        };
        // just the time, for the timer bubble's hover capsule ("Ends" / "18:45")
        let ends_clock = if self.running && !self.paused {
            self.ends_at().format("%H:%M").to_string()
        } else {
            String::new()
        };

        // Focus mode: the session as a list of phases (the setup preview strip, and the running
        // view's round dots), its length and when it would end if started now.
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
        let plan_mins: i32 = plan.iter().map(|p| p["mins"].as_i64().unwrap_or(0) as i32).sum();
        let focus_setup_ends = (Local::now() + chrono::Duration::minutes(plan_mins as i64))
            .format("Ends at %H:%M")
            .to_string();
        let (phase, round, session_rounds, phase_label) = match &self.focus {
            Some(f) => (f.phase.key(), f.round, f.rounds, f.phase.label()),
            None => ("", 0, 0, ""),
        };
        // index of the running phase in `plan` (focus r → 2(r-1), its break → 2(r-1)+1)
        let plan_index = match &self.focus {
            Some(f) => (f.round - 1) * 2 + if f.phase == FocusPhase::Focus { 0 } else { 1 },
            None => -1,
        };

        json!({
            "focusMode": s.timer_focus_mode,
            "focusMins": s.focus_mins,
            "breakMins": s.break_mins,
            "longBreakMins": s.long_break_mins,
            "focusRounds": rounds,
            "focusAutoNext": s.focus_auto_next,
            "focusPlan": plan,
            "focusPlanText": fmt_minutes(plan_mins),
            "focusSetupEnds": focus_setup_ends,
            "inSession": self.focus.is_some(),
            "phase": phase,
            "phaseLabel": phase_label,
            "round": round,
            "rounds": session_rounds,
            "planIndex": plan_index,
            "running": self.running,
            "paused": self.paused,
            "endsClock": ends_clock,
            "setupMins": self.setup_mins,
            "setupText": fmt_seconds(setup_secs),
            "setupEnds": setup_ends,
            "totalSecs": self.total_secs,
            "totalText": fmt_seconds(self.total_secs),
            "remSecs": self.rem_secs,
            "remText": fmt_seconds(self.rem_secs.ceil()),
            "runEnds": run_ends,
            "progress": self.progress(),
            "presets": presets,
        })
    }

    /// Home's "Now" card while a countdown runs (breaks are green, focus and plain timers orange).
    pub fn now_card(&self, t: &ThemeTokens) -> Value {
        let on_break = self.focus.as_ref().is_some_and(|f| f.phase != FocusPhase::Focus);
        json!({
            "kind": "timer",
            "page": "timer",
            "glyph": match &self.focus {
                _ if self.paused => "\u{E769}",
                Some(f) if f.phase == FocusPhase::Focus => "focus",
                Some(_) => "caffeine",
                None => "\u{E916}",
            },
            "title": if self.paused {
                format!("{} · paused", self.remaining_text())
            } else {
                format!("{} left", self.remaining_text())
            },
            "sub": match &self.focus {
                Some(f) if f.phase == FocusPhase::Focus => {
                    format!("Focus · round {} of {}", f.round, f.rounds)
                }
                Some(f) if f.phase == FocusPhase::Break => {
                    format!("Break · round {} of {} next", f.round + 1, f.rounds)
                }
                Some(_) => "Long break · session done".to_string(),
                None => format!("Timer · {} total", fmt_seconds(self.total_secs)),
            },
            "progress": self.progress(),
            "showProgress": true,
            "artUrl": "",
            "barColor": if on_break { t.green.to_qml() } else { t.orange.to_qml() },
            "quickAction": "timer:pauseToggle",
            "quickGlyph": if self.paused { "play" } else { "pause" },
        })
    }

    /// The badge on Home's Timer tile while a countdown runs.
    pub fn badge(&self) -> String {
        if self.paused {
            "II".to_string()
        } else {
            self.remaining_text()
        }
    }

    /// "Time's up!" (stays until clicked; the click stops the alarm).
    pub fn finished_toast(&self, t: &ThemeTokens) -> ToastEvent {
        ToastEvent::system("timer-done", PRI_URGENT, 0)
            .queueable()
            .glyph("\u{E916}")
            .accent(t.orange.to_qml())
            .title("Time's up!")
            .subtitle(format!(
                "{} timer finished · click to dismiss",
                fmt_seconds(self.total_secs)
            ))
            .on_click(ToastAction::StopAlarm)
    }
}

/// The color a Focus phase is shown in (and pinged with on the mini tab).
pub fn phase_accent(phase: FocusPhase, t: &ThemeTokens) -> String {
    if phase == FocusPhase::Focus {
        t.orange.to_qml()
    } else {
        t.green.to_qml()
    }
}

/// "Focus session complete · 4 rounds · 1 h 40 min of focus".
pub fn session_complete_toast(rounds: i32, focused_mins: i32, t: &ThemeTokens) -> ToastEvent {
    ToastEvent::system("focus-phase", PRI_SYSTEM, 5200)
        .queueable()
        .glyph("check")
        .accent(t.green.to_qml())
        .title("Focus session complete")
        .subtitle(format!(
            "{} round{} · {} of focus",
            rounds,
            if rounds == 1 { "" } else { "s" },
            fmt_minutes(focused_mins)
        ))
}

/// "Time for a break" / "Back to focus · round 2 of 4" when a phase ran out.
pub fn phase_toast(phase: FocusPhase, round: i32, rounds: i32, secs: f64, auto_next: bool, t: &ThemeTokens) -> ToastEvent {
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
    let subtitle = if auto_next {
        subtitle
    } else {
        format!("{} · resume when ready", subtitle)
    };
    ToastEvent::system("focus-phase", PRI_SYSTEM, 4200)
        .queueable()
        .glyph(glyph)
        .accent(phase_accent(phase, t))
        .title(title)
        .subtitle(subtitle)
}

/// "25 min", "1 h", "1 h 30 min"
pub fn fmt_minutes(m: i32) -> String {
    let m = m.max(0);
    match (m / 60, m % 60) {
        (0, r) => format!("{} min", r),
        (h, 0) => format!("{} h", h),
        (h, r) => format!("{} h {} min", h, r),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The same countdown described at different moments (as ticks leave it) must end at the same
    // wall-clock time, sub-second phase included: the "Ends" minute must not flicker.
    #[test]
    fn timer_ends_at_is_the_same_whenever_it_is_asked() {
        let end = Instant::now() + Duration::from_secs(1500);
        let mut t = Timer::new(25);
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

    fn walk(rounds: i32, long_break: bool) -> Vec<(FocusPhase, i32)> {
        let mut s = FocusSession { phase: FocusPhase::Focus, round: 1, rounds };
        let mut seen = vec![(s.phase, s.round)];
        while let Some(n) = s.next(long_break) {
            seen.push((n.phase, n.round));
            s = n;
        }
        seen
    }

    #[test]
    fn focus_session_alternates_and_ends_with_a_long_break() {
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

    #[test]
    fn a_countdown_runs_out() {
        let mut t = Timer::new(5);
        t.start(2.0);
        let t0 = t.last_tick;
        assert_eq!(t.tick(t0 + Duration::from_millis(100)), TimerTick::Show);
        assert_eq!(t.tick(t0 + Duration::from_millis(150)), TimerTick::Quiet);
        assert_eq!(t.tick(t0 + Duration::from_millis(2100)), TimerTick::Finished);
        assert!(!t.running());
    }

    #[test]
    fn a_phase_that_runs_out_waits_unless_auto_next() {
        let mut s = AppSettings::default();
        s.focus_rounds = 2;
        s.focus_auto_next = false;
        let mut t = Timer::new(5);
        t.start_focus(&s);
        assert!(matches!(t.advance(false, &s), FocusStep::Next { phase: FocusPhase::Break, .. }));
        assert!(t.paused());
        // skipping never waits
        assert!(matches!(t.advance(true, &s), FocusStep::Next { phase: FocusPhase::Focus, round: 2, .. }));
        assert!(!t.paused());
    }
}
