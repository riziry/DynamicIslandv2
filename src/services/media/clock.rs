//! `PlayClock`: the island's own clock for the playing song, which follows the player's real
//! moments (start, pause, resume, seek) and ignores blanked timelines and re-sent old positions.

use super::*;

/// What the player said about its timeline in one snapshot.
#[derive(Clone, Copy, Debug)]
pub(super) enum Report {
    /// no timeline (all zeros): Firefox / YouTube Music sends these mid-song, for a minute or more
    Blank,
    Timeline {
        /// the reported position as sent (re-sends of an old position repeat it exactly)
        raw: i64,
        /// that position carried forward to now
        pos: f64,
        dur: f64,
        /// sent within the last moment (not an old report we're only now looking at)
        fresh: bool,
    },
}

/// The island's own clock for the track that's on. A player's reports aren't always to be
/// believed: Firefox (YouTube Music) sometimes drops to a blank timeline mid-song for a minute or
/// more, and re-sends an old position stamped as new (seconds behind, in bursts, each followed by
/// a blank). Measured against YouTube Music's own clock, its reports at a song's start, a pause,
/// a resume or a seek are right to a few hundredths of a second. So the clock runs on its own
/// between reports and takes one only when it is plausible:
/// - blanks never move it;
/// - a report that agrees, or is ahead (a seek; a re-send is always behind), is taken;
/// - a fresh report that comes with a pause or a resume is taken;
/// - a report far behind (8 s and more) and fresh is a seek back, and is taken;
/// - a report a few seconds behind is a re-send unless no blank follows it within 0.4 s (then the
///   player really did stall, and it's taken); a position already reported is never taken again.
#[derive(Clone, Debug)]
pub(super) struct PlayClock {
    pub(super) pos: f64,
    at: Instant,
    playing: bool,
    rate: f64,
    pub(super) dur: f64,
    /// anchored by a report (not only our own stopwatch from the track's start)
    pub(super) reported: bool,
    seen: Vec<i64>,
    /// a report behind the clock, waiting to see whether a blank follows it: (pos then, when)
    pending: Option<(f64, Instant)>,
    /// after our own seek the player's reports catch up: ignore them briefly
    hold_until: Option<Instant>,
}

impl PlayClock {
    pub(super) fn stopwatch(now: Instant, playing: bool) -> Self {
        Self {
            pos: 0.0,
            at: now,
            playing,
            rate: 1.0,
            dur: 0.0,
            reported: false,
            seen: Vec::new(),
            pending: None,
            hold_until: None,
        }
    }

    pub(super) fn pos_at(&self, now: Instant) -> f64 {
        let run = if self.playing {
            now.saturating_duration_since(self.at).as_secs_f64() * self.rate
        } else {
            0.0
        };
        let p = (self.pos + run).max(0.0);
        if self.dur > 1.0 {
            p.min(self.dur)
        } else {
            p
        }
    }

    /// Moves to `pos` now (our own seek), and lets the player catch up before believing it again.
    pub(super) fn seek(&mut self, pos: f64, now: Instant) {
        self.pos = pos;
        self.at = now;
        self.reported = true;
        self.pending = None;
        self.hold_until = Some(now + Duration::from_millis(1200));
    }

    pub(super) fn step(&mut self, now: Instant, playing: bool, rate: f64, report: Report) {
        let cur = self.pos_at(now);
        let status_changed = playing != self.playing;
        self.pos = cur;
        self.at = now;
        self.playing = playing;
        self.rate = rate;
        match report {
            Report::Blank => {
                // the blank that ends a burst of re-sends: what waited before it was one of them
                self.pending = None;
            }
            Report::Timeline { raw, pos, dur, fresh } => {
                if dur > 1.0 {
                    self.dur = dur;
                }
                let repeat = self.seen.contains(&raw);
                if !repeat {
                    self.seen.push(raw);
                    if self.seen.len() > 32 {
                        self.seen.remove(0);
                    }
                }
                if self.hold_until.is_some_and(|h| now < h) {
                    return;
                }
                let d = pos - cur;
                let take = (status_changed && fresh)
                    || !self.reported
                    || (d >= -0.75 && !(repeat && d > 0.75))
                    || (d < -8.0 && fresh && !repeat);
                if take {
                    self.pos = pos;
                    self.reported = true;
                    self.pending = None;
                } else if fresh && !repeat && d < -0.75 && self.pending.is_none() {
                    self.pending = Some((pos, now));
                }
            }
        }
        if let Some((p, at)) = self.pending {
            if now.saturating_duration_since(at) >= Duration::from_millis(400) {
                let run = if playing {
                    now.saturating_duration_since(at).as_secs_f64() * rate
                } else {
                    0.0
                };
                self.pos = p + run;
                self.pending = None;
            }
        }
    }
}

#[cfg(test)]
mod clock_tests {
    use super::*;

    fn tl(raw_secs: f64, pos: f64, fresh: bool) -> Report {
        Report::Timeline { raw: (raw_secs * 1e7) as i64, pos, dur: 240.0, fresh }
    }

    #[test]
    fn blanks_mid_song_dont_move_the_clock() {
        let t0 = Instant::now();
        let mut c = PlayClock::stopwatch(t0, true);
        c.step(t0, true, 1.0, tl(0.0, 0.0, true));
        let t1 = t0 + Duration::from_secs(50);
        c.step(t1, true, 1.0, Report::Blank);
        assert!((c.pos_at(t1) - 50.0).abs() < 1e-6);
        assert_eq!(c.dur, 240.0);
    }

    #[test]
    fn resent_old_positions_are_ignored() {
        // the 11:39 burst: 49.85 sent three times over 5 s, each followed by a blank
        let t0 = Instant::now();
        let mut c = PlayClock::stopwatch(t0, true);
        c.step(t0, true, 1.0, tl(41.0, 41.0, true));
        let at = |s: f64| t0 + Duration::from_secs_f64(s);
        c.step(at(10.0), true, 1.0, tl(49.85, 49.85, true)); // 1.15 s behind: waits
        c.step(at(10.1), true, 1.0, Report::Blank); // the blank: it was a re-send
        c.step(at(11.6), true, 1.0, tl(49.85, 49.85, true)); // repeat
        c.step(at(11.7), true, 1.0, Report::Blank);
        c.step(at(15.2), true, 1.0, tl(49.85, 49.85, true));
        c.step(at(15.3), true, 1.0, Report::Blank);
        c.step(at(16.0), true, 1.0, Report::Blank);
        assert!((c.pos_at(at(16.0)) - 57.0).abs() < 1e-6, "{}", c.pos_at(at(16.0)));
    }

    #[test]
    fn a_real_stall_is_taken_when_no_blank_follows() {
        let t0 = Instant::now();
        let at = |s: f64| t0 + Duration::from_secs_f64(s);
        let mut c = PlayClock::stopwatch(t0, true);
        c.step(t0, true, 1.0, tl(10.0, 10.0, true));
        // the player buffered for 2 s: at 20 s it reports 28
        c.step(at(20.0), true, 1.0, tl(28.0, 28.0, true));
        assert!((c.pos_at(at(20.0)) - 30.0).abs() < 1e-6); // still ours while it waits
        c.step(at(20.5), true, 1.0, tl(28.0, 28.5, false));
        assert!((c.pos_at(at(20.5)) - 28.5).abs() < 1e-6, "{}", c.pos_at(at(20.5)));
    }

    #[test]
    fn seeks_pauses_and_resumes_are_followed() {
        let t0 = Instant::now();
        let at = |s: f64| t0 + Duration::from_secs_f64(s);
        let mut c = PlayClock::stopwatch(t0, true);
        c.step(t0, true, 1.0, tl(5.0, 5.0, true));
        // forward seek
        c.step(at(2.0), true, 1.0, tl(90.0, 90.0, true));
        assert!((c.pos_at(at(2.0)) - 90.0).abs() < 1e-6);
        // seek back far
        c.step(at(3.0), true, 1.0, tl(20.0, 20.0, true));
        assert!((c.pos_at(at(3.0)) - 20.0).abs() < 1e-6);
        // pause: the clock stops, the paused position is taken
        c.step(at(10.0), false, 1.0, tl(26.9, 26.9, true));
        assert!((c.pos_at(at(60.0)) - 26.9).abs() < 1e-6);
        // resume
        c.step(at(60.0), true, 1.0, tl(26.95, 26.95, true));
        assert!((c.pos_at(at(64.0)) - 30.95).abs() < 1e-6);
    }

    #[test]
    fn an_old_report_seen_at_a_pause_doesnt_rewind() {
        // the pause arrives before the timeline catches up: the timeline is still the song's
        // start, 60 s old; then the real paused position comes
        let t0 = Instant::now();
        let at = |s: f64| t0 + Duration::from_secs_f64(s);
        let mut c = PlayClock::stopwatch(t0, true);
        c.step(t0, true, 1.0, tl(0.0, 0.0, true));
        c.step(at(60.0), false, 1.0, tl(0.0, 0.0, false));
        assert!((c.pos_at(at(60.0)) - 60.0).abs() < 1e-6);
        c.step(at(60.05), false, 1.0, tl(60.02, 60.02, true));
        assert!((c.pos_at(at(61.0)) - 60.02).abs() < 1e-6);
    }

    #[test]
    fn a_restart_carries_on_from_where_the_song_was() {
        let r = ResumePoint {
            title: "Song".into(),
            artist: "Band".into(),
            pos: 100.0,
            dur: 240.0,
            playing: true,
            at_ms: 1_000_000,
        };
        // 25 s later, same song: it went on playing
        assert_eq!(resume_pos(&r, "Song", "Band", 1_025_000), Some(125.0));
        // another song, too long ago, or past its end: no
        assert_eq!(resume_pos(&r, "Other", "Band", 1_025_000), None);
        assert_eq!(resume_pos(&r, "Song", "Band", 1_000_000 + 700_000), None);
        assert_eq!(resume_pos(&r, "Song", "Band", 1_000_000 + 150_000), None);
        // it was paused: it stays where it was
        let paused = ResumePoint { playing: false, ..r };
        assert_eq!(resume_pos(&paused, "Song", "Band", 1_300_000), Some(100.0));
    }

    #[test]
    fn our_own_seek_isnt_undone_by_late_reports() {
        let t0 = Instant::now();
        let at = |s: f64| t0 + Duration::from_secs_f64(s);
        let mut c = PlayClock::stopwatch(t0, true);
        c.step(t0, true, 1.0, tl(30.0, 30.0, true));
        c.seek(120.0, at(1.0));
        c.step(at(1.2), true, 1.0, tl(31.2, 31.2, true)); // the old position, before the player moved
        assert!((c.pos_at(at(1.2)) - 120.2).abs() < 1e-6);
    }
}

