//! Lyrics for the song that's on: LRCLIB lookups (with a session cache), timing nudges, the
//! Lyrics slice (the Media page's view) and the line on the closed pill.
//!
//! Owns what was found for which song, the lookup bookkeeping and the pill's line. The song comes
//! in as a `MediaSnapshot` and its position as a number; per-song nudges live in the settings
//! (they're remembered), so those are passed in.

use crate::lyrics::Lyrics;
use crate::services::media::MediaSnapshot;
use crate::services::{AppEvent, EventSink};
use crate::store::AppSettings;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::thread;
use std::time::{Duration, Instant};

/// Lyrics light up this much before their time stamp: a line that appears a beat early reads as in
/// time, one that is late reads as lagging (the Media page uses the same lead).
pub const LYRIC_LEAD_SECS: f64 = 0.3;
/// Text size of the line on the closed pill (`LyricTicker` in ClosedPill.qml); sizes the pill.
pub const PILL_LYRIC_PX: f64 = 12.0;

/// What following the song did.
#[derive(Default)]
pub struct LyricsFollow {
    /// a different song came on: the old lyrics are gone (Lyrics + Island slices)
    pub song_changed: bool,
    /// a lookup started and the view now says "loading" (Lyrics slice)
    pub loading: bool,
}

pub struct LyricsState {
    /// the song they're for ("title|artist"), "" when nothing plays
    key: String,
    /// when that song started being followed (the lookup waits a little for its length)
    key_at: Instant,
    lyrics: Option<Lyrics>,
    /// "off" | "loading" | "synced" | "plain" | "instrumental" | "none" | "error"
    state: &'static str,
    error: String,
    /// bumped per song: a lookup that answers for an older one is dropped
    gen: u32,
    loading: bool,
    due: Option<Instant>,
    /// songs already looked up this session (a replayed song isn't asked for again)
    cache: HashMap<String, Option<Lyrics>>,
    /// the line on the closed pill (index into the synced lines; None = the title), and a counter
    /// bumped on every change (the pill rolls to the new line on it)
    pill_line: Option<usize>,
    pill_seq: u32,
    /// how wide this song's lines usually are (sizes the pill once per song, not per line)
    text_w: f64,
}

impl LyricsState {
    pub fn new(now: Instant) -> Self {
        Self {
            key: String::new(),
            key_at: now,
            lyrics: None,
            state: "off",
            error: String::new(),
            gen: 0,
            loading: false,
            due: None,
            cache: HashMap::new(),
            pill_line: None,
            pill_seq: 0,
            text_w: 0.0,
        }
    }

    pub fn gen(&self) -> u32 {
        self.gen
    }

    pub fn synced(&self) -> bool {
        matches!(self.lyrics, Some(Lyrics::Synced(_)))
    }

    /// The usual width of this song's lines at the pill's text size (0 without synced lyrics).
    pub fn text_width(&self) -> f64 {
        self.text_w
    }

    pub fn pill_seq(&self) -> u32 {
        self.pill_seq
    }

    fn set(&mut self, l: Option<Lyrics>) {
        self.state = match &l {
            Some(Lyrics::Synced(_)) => "synced",
            Some(Lyrics::Plain(_)) => "plain",
            Some(Lyrics::Instrumental) => "instrumental",
            None => "none",
        };
        self.error.clear();
        self.due = None;
        self.text_w = match &l {
            Some(Lyrics::Synced(lines)) => crate::lyrics::typical_width(lines, PILL_LYRIC_PX),
            _ => 0.0,
        };
        self.lyrics = l;
        self.drop_pill_line();
    }

    /// The pill's line no longer belongs to the lyrics that are loaded: show the title until the
    /// next tick picks the line again (an old index must never reach new lines).
    fn drop_pill_line(&mut self) {
        if self.pill_line.take().is_some() {
            self.pill_seq = self.pill_seq.wrapping_add(1);
        }
    }

    /// Follows the song that's on: a new song drops the old lyrics and, after a short settle (quick
    /// skips aren't looked up; the length often arrives a moment after the title), looks it up on
    /// a worker thread (the answer comes back as `AppEvent::LyricsLoaded`).
    pub fn follow(&mut self, m: &MediaSnapshot, enabled: bool, now: Instant, sink: &EventSink) -> LyricsFollow {
        let mut out = LyricsFollow::default();
        let key = if m.has_session && m.has_media && !m.title.trim().is_empty() {
            format!("{}|{}", m.title.trim(), m.artist.trim())
        } else {
            String::new()
        };
        if key != self.key {
            self.key = key;
            self.key_at = now;
            self.gen = self.gen.wrapping_add(1);
            self.loading = false;
            self.lyrics = None;
            self.text_w = 0.0;
            self.drop_pill_line();
            self.error.clear();
            if self.key.is_empty() || !enabled {
                self.state = "off";
                self.due = None;
            } else if let Some(hit) = self.cache.get(&self.key).cloned() {
                self.set(hit);
            } else {
                self.state = "loading";
                self.due = Some(now + Duration::from_millis(1200));
            }
            out.song_changed = true;
        }
        if !enabled || self.loading || self.key.is_empty() {
            return out;
        }
        let Some(due) = self.due else { return out };
        if now < due {
            return out;
        }
        // The length tells this cut of the song from others (a video with a longer intro has
        // different timing). Players often report it a moment after the title: wait up to 6 s.
        if m.duration_secs <= 1.0 && now.saturating_duration_since(self.key_at) < Duration::from_secs(6) {
            self.due = Some(now + Duration::from_millis(400));
            return out;
        }
        self.due = None;
        self.loading = true;
        if self.state != "loading" {
            self.state = "loading";
            out.loading = true;
        }
        let (title, artist, dur) = (m.title.clone(), m.artist.clone(), m.duration_secs);
        let sink = sink.clone();
        let gen = self.gen;
        thread::spawn(move || {
            let res = crate::lyrics::fetch(&title, &artist, dur);
            sink.send(AppEvent::LyricsLoaded { gen, res });
        });
        out
    }

    /// A lookup answered. False when it was for a song that isn't on any more.
    pub fn on_loaded(&mut self, gen: u32, res: Result<Option<Lyrics>, String>, now: Instant) -> bool {
        if gen != self.gen {
            return false;
        }
        self.loading = false;
        match res {
            Ok(l) => {
                // a day of listening is a few hundred songs: start over rather than grow
                if self.cache.len() >= 300 {
                    self.cache.clear();
                }
                self.cache.insert(self.key.clone(), l.clone());
                self.set(l);
            }
            Err(e) => {
                // try again later while the same song is on
                self.state = "error";
                self.error = e;
                self.due = Some(now + Duration::from_secs(45));
            }
        }
        true
    }

    /// The Lyrics setting changed: the next `follow` starts over for the song that's on (turned
    /// off, what was found is forgotten).
    pub fn restart(&mut self, enabled: bool) {
        if !enabled {
            self.cache.clear();
        }
        // a key no song has, so the current one counts as new
        self.key = "\u{0}".into();
    }

    /// The timing nudge for the song that's on (seconds; + = the words come later). Set with the
    /// − / + buttons in the Media page's lyrics view and kept per song in `offsets`.
    pub fn song_offset(&self, offsets: &HashMap<String, f64>) -> f64 {
        offsets.get(&self.key).copied().unwrap_or(0.0)
    }

    /// How much later the words come in all: the song's own nudge plus the timing for every song
    /// (Settings → Pages → Media lyrics).
    pub fn offset(&self, s: &AppSettings) -> f64 {
        self.song_offset(&s.lyrics_offsets) + s.lyrics_delay
    }

    /// Moves this song's lyrics `delta` seconds later (or earlier, negative); `reset` puts them
    /// back on time. False when no song is on (nothing changed).
    pub fn nudge(&self, offsets: &mut HashMap<String, f64>, delta: f64, reset: bool) -> bool {
        if self.key.is_empty() {
            return false;
        }
        let cur = self.song_offset(offsets);
        let next = if reset { 0.0 } else { ((cur + delta) * 20.0).round() / 20.0 }.clamp(-15.0, 15.0);
        if next.abs() < 0.01 {
            offsets.remove(&self.key);
        } else {
            // a long listening history of nudges: start over rather than grow without end
            if offsets.len() >= 300 && !offsets.contains_key(&self.key) {
                offsets.clear();
            }
            offsets.insert(self.key.clone(), next);
        }
        true
    }

    /// Lyrics may ride on the closed pill: on in Settings and synced lyrics for this song (the
    /// caller adds "music has the pill").
    pub fn may_ride_pill(&self, s: &AppSettings) -> bool {
        s.lyrics && s.lyrics_on_pill && self.synced()
    }

    /// Picks the pill's line for this moment. `show`: the pill could show lyrics now; `pos`: the
    /// song's position. True when the line changed (re-publish the island: every few seconds
    /// while someone sings, never per tick).
    pub fn follow_pill(&mut self, show: bool, pos: f64, s: &AppSettings) -> bool {
        let want = match &self.lyrics {
            Some(Lyrics::Synced(lines)) if show => {
                crate::lyrics::pill_line(lines, pos + LYRIC_LEAD_SECS - self.offset(s))
            }
            _ => None,
        };
        if want == self.pill_line {
            return false;
        }
        if crate::app_info::debug_enabled() {
            // FLUX_DEBUG: when each line showed, against the media position (timing checks)
            let line = match (&self.lyrics, want) {
                (Some(Lyrics::Synced(lines)), Some(i)) => lines.get(i),
                _ => None,
            };
            crate::app_info::log_trace(&format!(
                "pill lyric {:?} t={:.2} pos={:.3} \"{}\"",
                want,
                line.map_or(-1.0, |l| l.t),
                pos,
                line.map_or("", |l| l.text.as_str())
            ));
        }
        self.pill_line = want;
        self.pill_seq = self.pill_seq.wrapping_add(1);
        true
    }

    /// The pill's line and how long until the next one (seconds): "" between lines.
    pub fn pill_text(&self) -> (String, f64) {
        match (&self.lyrics, self.pill_line) {
            (Some(Lyrics::Synced(lines)), Some(i)) => match lines.get(i) {
                Some(l) => (
                    l.text.clone(),
                    lines.get(i + 1).map_or(4.0, |n| (n.t - l.t).clamp(0.5, 30.0)),
                ),
                None => (String::new(), 0.0),
            },
            _ => (String::new(), 0.0),
        }
    }

    /// The Lyrics slice: re-sent only when the song or what was found changes (the Media page works
    /// out the current line from the media position itself).
    pub fn slice(&self, s: &AppSettings) -> Value {
        let (lines, plain) = match &self.lyrics {
            Some(Lyrics::Synced(ls)) => (
                ls.iter()
                    .map(|l| json!({ "t": (l.t * 100.0).round() / 100.0, "text": l.text }))
                    .collect::<Vec<_>>(),
                String::new(),
            ),
            Some(Lyrics::Plain(p)) => (Vec::new(), p.clone()),
            _ => (Vec::new(), String::new()),
        };
        json!({
            "enabled": s.lyrics,
            "state": if s.lyrics { self.state } else { "disabled" },
            "key": self.key,
            "gen": self.gen,
            "lines": lines,
            "plain": plain,
            "error": self.error,
            // how much later the words come (+): the page takes it off the media position;
            // `songOffset` is this song's own nudge (shown beside its − / +)
            "offset": self.offset(s),
            "songOffset": self.song_offset(&s.lyrics_offsets),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::LyricLine;

    fn playing(title: &str) -> MediaSnapshot {
        MediaSnapshot {
            has_session: true,
            has_media: true,
            playing: true,
            title: title.into(),
            artist: "Hindia".into(),
            duration_secs: 200.0,
            ..MediaSnapshot::default()
        }
    }

    fn sink() -> EventSink {
        EventSink::new(std::sync::mpsc::channel().0)
    }

    #[test]
    fn a_new_song_waits_then_a_stale_answer_is_dropped() {
        let t0 = Instant::now();
        let mut l = LyricsState::new(t0);
        let f = l.follow(&playing("A"), true, t0, &sink());
        assert!(f.song_changed && !f.loading);
        let old_gen = l.gen();
        // the next song comes on before the answer for the first
        l.follow(&playing("B"), true, t0, &sink());
        assert!(!l.on_loaded(old_gen, Ok(None), t0));
        assert!(l.on_loaded(l.gen(), Ok(Some(Lyrics::Instrumental)), t0));
    }

    #[test]
    fn the_pill_follows_the_lines_and_nudges_move_them() {
        let t0 = Instant::now();
        let mut s = AppSettings::default();
        s.lyrics = true;
        s.lyrics_on_pill = true;
        let mut l = LyricsState::new(t0);
        l.follow(&playing("A"), true, t0, &sink());
        let lines = vec![
            LyricLine { t: 0.0, text: "one".into() },
            LyricLine { t: 5.0, text: "two".into() },
            LyricLine { t: 10.0, text: "three".into() },
        ];
        l.on_loaded(l.gen(), Ok(Some(Lyrics::Synced(lines))), t0);
        assert!(l.may_ride_pill(&s));
        assert!(l.follow_pill(true, 6.0, &s));
        assert_eq!(l.pill_text().0, "two");
        assert!(!l.follow_pill(true, 6.5, &s));
        // the words come 2 s later: at 6 s the first line is still on
        let mut offsets = HashMap::new();
        assert!(l.nudge(&mut offsets, 2.0, false));
        s.lyrics_offsets = offsets;
        l.follow_pill(true, 6.0, &s);
        assert_eq!(l.pill_text().0, "one");
    }
}
