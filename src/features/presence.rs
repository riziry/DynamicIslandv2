//! Presence: how much of the island shows. A fullscreen app or a window under the island can tuck
//! it into the mini tab at the top edge; the pointer coming near makes the tab peek, and resting on
//! it reveals the full pill again.
//!
//! Owns the fullscreen / overlap reading (and the `--ipc fs` override) and the tab's peek / reveal
//! state. The window checks themselves (Win32) are the caller's: it passes their results in.

use crate::features::toasts::PRI_TRACK;
use crate::store::AppSettings;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Presence {
    fullscreen: bool,
    /// `--ipc fs on|off` pins the fullscreen reading (for testing); None = detect
    fs_override: Option<bool>,
    window_overlap: bool,
    /// the pointer is near the tab: it grows a little
    peek: bool,
    /// the pointer rested on the tab (or it was clicked): the full pill is back for now
    reveal: bool,
    dwell_since: Option<Instant>,
    /// `--ipc minipeek` holds the peek for a few seconds (screenshots, testing)
    peek_hold_until: Option<Instant>,
}

impl Presence {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    pub fn peek(&self) -> bool {
        self.peek
    }

    pub fn revealed(&self) -> bool {
        self.reveal
    }

    /// Whether the island should be the mini tab: closed, no toast that may show, and a fullscreen
    /// app (Settings: notch over fullscreen) or, per the Visibility setting, a window under it.
    /// A toast over a quiet fullscreen app keeps the tab only while it's track-level or lower.
    pub fn want_tab(&self, island_open: bool, toast_priority: Option<i32>, s: &AppSettings) -> bool {
        if island_open {
            return false;
        }
        if let Some(p) = toast_priority {
            if !self.fullscreen || !s.fullscreen_quiet || p > PRI_TRACK {
                return false;
            }
        }
        if self.fullscreen {
            return s.fullscreen_notch;
        }
        match s.visibility {
            1 => self.window_overlap,
            2 => true,
            _ => false,
        }
    }

    /// A click on the tab brings the pill back.
    pub fn reveal(&mut self) {
        self.reveal = true;
    }

    pub fn set_override(&mut self, fs: Option<bool>) {
        self.fs_override = fs;
    }

    pub fn hold_peek(&mut self, until: Option<Instant>) {
        self.peek_hold_until = until;
    }

    /// The window checks ran: true when the fullscreen / overlap reading changed.
    pub fn set_topology(&mut self, detected_fullscreen: bool, overlap: bool) -> bool {
        let fs = self.fs_override.unwrap_or(detected_fullscreen);
        if fs == self.fullscreen && overlap == self.window_overlap {
            return false;
        }
        self.fullscreen = fs;
        self.window_overlap = overlap;
        true
    }

    /// While the tab is up: follows the pointer. `dx` = physical pixels from the tab's centre line,
    /// `dy` = pixels below the screen's top; `scale` = the island's size setting, `dpr` = the
    /// screen's pixel ratio. True when the tab must be redrawn (peek or reveal changed).
    pub fn follow_cursor(
        &mut self,
        dx: f64,
        dy: f64,
        scale: f64,
        dpr: f64,
        island_hovered: bool,
        now: Instant,
    ) -> bool {
        let hold_peek = self.peek_hold_until.is_some_and(|u| now < u);
        let near = hold_peek || (dx < 150.0 * scale * dpr && dy < 44.0 * dpr);
        // measured against the tab as it is now (it is bigger while it peeks)
        let over_tab = dx < (if self.peek { 72.0 } else { 60.0 }) * scale * dpr
            && dy < (if self.peek { 14.0 } else { 10.0 }) * dpr;

        let mut changed = false;
        if near != self.peek {
            self.peek = near;
            changed = true;
        }
        if over_tab {
            let since = *self.dwell_since.get_or_insert(now);
            if !self.reveal && now.saturating_duration_since(since) >= Duration::from_millis(160) {
                self.reveal = true;
                changed = true;
            }
        } else {
            self.dwell_since = None;
            if self.reveal && !near && !island_hovered {
                self.reveal = false;
                changed = true;
            }
        }
        changed
    }

    /// The tab isn't wanted any more: forget peek and reveal (nothing to redraw, it's gone).
    pub fn leave_tab(&mut self) {
        self.peek = false;
        self.reveal = false;
    }

    /// The tab is reacting to the pointer (the tick stays quick).
    pub fn busy(&self) -> bool {
        self.peek || self.reveal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resting_on_the_tab_reveals_the_pill_and_leaving_hides_it() {
        let mut p = Presence::new();
        let t0 = Instant::now();
        // approaching: peek
        assert!(p.follow_cursor(100.0, 30.0, 1.0, 1.0, false, t0));
        assert!(p.peek() && !p.revealed());
        // on the tab, but not long enough yet
        assert!(!p.follow_cursor(10.0, 5.0, 1.0, 1.0, false, t0));
        assert!(p.follow_cursor(10.0, 5.0, 1.0, 1.0, false, t0 + Duration::from_millis(200)));
        assert!(p.revealed());
        // far away again
        assert!(p.follow_cursor(900.0, 300.0, 1.0, 1.0, false, t0 + Duration::from_millis(400)));
        assert!(!p.peek() && !p.revealed());
    }

    #[test]
    fn override_pins_fullscreen() {
        let mut p = Presence::new();
        p.set_override(Some(true));
        assert!(p.set_topology(false, false));
        assert!(p.fullscreen());
        assert!(!p.set_topology(false, false));
    }
}
