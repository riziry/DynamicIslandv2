//! Lyrics: fetching (LRCLIB), timing nudges, the Media page view and the line on the closed pill.

use super::*;

impl AppController {
    pub(crate) fn set_lyrics(&mut self, l: Option<crate::lyrics::Lyrics>) {
        use crate::lyrics::Lyrics;
        self.lyrics_state = match &l {
            Some(Lyrics::Synced(_)) => "synced",
            Some(Lyrics::Plain(_)) => "plain",
            Some(Lyrics::Instrumental) => "instrumental",
            None => "none",
        };
        self.lyrics_error.clear();
        self.lyrics_due = None;
        self.lyrics_text_w = match &l {
            Some(Lyrics::Synced(lines)) => crate::lyrics::typical_width(lines, PILL_LYRIC_PX),
            _ => 0.0,
        };
        self.lyrics = l;
        self.drop_pill_lyric();
    }

    /// The timing nudge for the song that's on (seconds; + = the words come later). Set with the
    /// − / + buttons in the Media page's lyrics view and kept per song.
    pub fn song_lyrics_offset(&self) -> f64 {
        self.store
            .s
            .lyrics_offsets
            .get(&self.lyrics_key)
            .copied()
            .unwrap_or(0.0)
    }

    /// How much later the words come in all: the song's own nudge plus the timing for every song
    /// (Settings → Pages → Media lyrics).
    pub fn lyrics_offset(&self) -> f64 {
        self.song_lyrics_offset() + self.store.s.lyrics_delay
    }

    /// Moves this song's lyrics `delta` seconds later (or earlier, negative); 0 resets.
    pub fn nudge_lyrics(&mut self, delta: f64, reset: bool) {
        if self.lyrics_key.is_empty() {
            return;
        }
        let cur = self.song_lyrics_offset();
        let next = if reset {
            0.0
        } else {
            ((cur + delta) * 20.0).round() / 20.0
        }
        .clamp(-15.0, 15.0);
        let offsets = &mut self.store.s.lyrics_offsets;
        if next.abs() < 0.01 {
            offsets.remove(&self.lyrics_key);
        } else {
            // a long listening history of nudges: start over rather than grow without end
            if offsets.len() >= 300 && !offsets.contains_key(&self.lyrics_key) {
                offsets.clear();
            }
            offsets.insert(self.lyrics_key.clone(), next);
        }
        // several clicks in a row are one write
        self.settings_save_due = Some(Instant::now() + Duration::from_millis(800));
        self.push_lyrics();
        self.update_pill_lyric(Instant::now());
    }

    /// The pill's line no longer belongs to the lyrics that are loaded: show the title until the
    /// next tick picks the line again (an old index must never reach new lines).
    pub(crate) fn drop_pill_lyric(&mut self) {
        if self.pill_lyric.take().is_some() {
            self.pill_lyric_seq = self.pill_lyric_seq.wrapping_add(1);
        }
    }

    /// Lyrics ride on the closed pill: on in Settings, synced lyrics for this song, and music has
    /// the pill (the pill is then sized for the song's lines and shows the one being sung).
    pub fn lyrics_on_pill(&self, now: Instant) -> bool {
        let s = &self.store.s;
        s.lyrics
            && s.lyrics_on_pill
            && matches!(self.lyrics, Some(crate::lyrics::Lyrics::Synced(_)))
            && self.music_active_on_pill(now)
    }

    /// Picks the pill's line for this moment; re-publishes the island only when it changes (every
    /// few seconds while someone sings, never per tick).
    pub(crate) fn update_pill_lyric(&mut self, now: Instant) {
        // Followed while the pill (or the open island, so it's ready the moment it closes) could
        // show it; not while the island is tucked into the tab over a fullscreen app, where it
        // would only re-publish the island for nothing.
        let tucked = self.want_mini() && !self.mini_reveal;
        let want = match &self.lyrics {
            Some(crate::lyrics::Lyrics::Synced(lines)) if self.lyrics_on_pill(now) && !tucked => {
                let pos = self.interpolated_media_pos(now) + LYRIC_LEAD_SECS - self.lyrics_offset();
                crate::lyrics::pill_line(lines, pos)
            }
            _ => None,
        };
        if want != self.pill_lyric {
            if crate::app_info::debug_enabled() {
                // DI_DEBUG: when each line showed, against the media position (timing checks)
                let line = match (&self.lyrics, want) {
                    (Some(crate::lyrics::Lyrics::Synced(lines)), Some(i)) => lines.get(i),
                    _ => None,
                };
                crate::app_info::log_trace(&format!(
                    "pill lyric {:?} t={:.2} pos={:.3} \"{}\"",
                    want,
                    line.map_or(-1.0, |l| l.t),
                    self.interpolated_media_pos(now),
                    line.map_or("", |l| l.text.as_str())
                ));
            }
            self.pill_lyric = want;
            self.pill_lyric_seq = self.pill_lyric_seq.wrapping_add(1);
            self.push_island();
        }
    }

    /// Follows the song that's on: a new song drops the old lyrics and, after a short settle (quick
    /// skips aren't looked up; the length often arrives a moment after the title), looks it up.
    pub fn maybe_fetch_lyrics(&mut self, now: Instant) {
        let m = &self.media;
        let key = if m.has_session && m.has_media && !m.title.trim().is_empty() {
            format!("{}|{}", m.title.trim(), m.artist.trim())
        } else {
            String::new()
        };
        if key != self.lyrics_key {
            self.lyrics_key = key;
            self.lyrics_key_at = now;
            self.lyrics_gen = self.lyrics_gen.wrapping_add(1);
            self.lyrics_loading = false;
            self.lyrics = None;
            self.lyrics_text_w = 0.0;
            self.drop_pill_lyric();
            self.lyrics_error.clear();
            if self.lyrics_key.is_empty() || !self.store.s.lyrics {
                self.lyrics_state = "off";
                self.lyrics_due = None;
            } else if let Some(hit) = self.lyrics_cache.get(&self.lyrics_key).cloned() {
                self.set_lyrics(hit);
            } else {
                self.lyrics_state = "loading";
                self.lyrics_due = Some(now + Duration::from_millis(1200));
            }
            self.push_lyrics();
            // the pill drops (or, from the cache, takes) its lyrics width with the song
            self.push_island();
        }
        if !self.store.s.lyrics || self.lyrics_loading || self.lyrics_key.is_empty() {
            return;
        }
        let Some(due) = self.lyrics_due else { return };
        if now < due {
            return;
        }
        // The length tells this cut of the song from others (a video with a longer intro has
        // different timing). Players often report it a moment after the title: wait up to 6 s.
        if self.media.duration_secs <= 1.0
            && now.saturating_duration_since(self.lyrics_key_at) < Duration::from_secs(6)
        {
            self.lyrics_due = Some(now + Duration::from_millis(400));
            return;
        }
        self.lyrics_due = None;
        self.lyrics_loading = true;
        if self.lyrics_state != "loading" {
            self.lyrics_state = "loading";
            self.push_lyrics();
        }
        let (title, artist) = (self.media.title.clone(), self.media.artist.clone());
        let dur = self.media.duration_secs;
        let sink = self.sink.clone();
        let gen = self.lyrics_gen;
        thread::spawn(move || {
            let res = crate::lyrics::fetch(&title, &artist, dur);
            sink.send(AppEvent::LyricsLoaded { gen, res });
        });
    }

    /// The Lyrics setting changed: start over for the song that's on.
    pub fn reset_lyrics(&mut self) {
        if !self.store.s.lyrics {
            self.lyrics_cache.clear();
        }
        // forget the key so the next tick treats the current song as new
        self.lyrics_key = "\u{0}".into();
        self.maybe_fetch_lyrics(Instant::now());
    }

    /// The Lyrics slice: re-sent only when the song or what was found changes (the Media page works
    /// out the current line from the media position itself).
    pub fn push_lyrics(&self) {
        use crate::lyrics::Lyrics;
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
        qt::set_slice(
            SliceId::Lyrics,
            &json!({
                "enabled": self.store.s.lyrics,
                "state": if self.store.s.lyrics { self.lyrics_state } else { "disabled" },
                "key": self.lyrics_key,
                "gen": self.lyrics_gen,
                "lines": lines,
                "plain": plain,
                "error": self.lyrics_error,
                // how much later the words come (+): the page takes it off the media position;
                // `songOffset` is this song's own nudge (shown beside its − / +)
                "offset": self.lyrics_offset(),
                "songOffset": self.song_lyrics_offset(),
            }),
        );
    }

}
