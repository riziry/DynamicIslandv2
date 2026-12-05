//! The song ↔ lyrics glue: lyrics follow the song the media subsystem reports, the pill's line
//! follows its position, and nudges re-time both views.

use super::*;

impl AppController {
    /// Lyrics follow the song that's on (a new song drops the old lyrics, a lookup starts later).
    pub(super) fn follow_song(&mut self, now: Instant) {
        let f = self.lyrics.follow(self.media.snap(), self.store.s.lyrics, now, &self.sink);
        if f.song_changed {
            self.push_lyrics();
            // the pill drops (or, from the cache, takes) its lyrics width with the song
            self.push_island();
        } else if f.loading {
            self.push_lyrics();
        }
    }

    /// Picks the pill's line for this moment; re-publishes the island only when it changes.
    /// Followed while the pill (or the open island, so it's ready the moment it closes) could show
    /// it; not while the island is tucked into the tab, where it would only re-publish for nothing.
    pub(super) fn update_pill_lyric(&mut self, now: Instant) {
        let show = self.lyrics_on_pill(now) && !self.in_tab();
        let pos = self.media.position(now);
        if self.lyrics.follow_pill(show, pos, &self.store.s) {
            self.push_island();
        }
    }

    /// The Lyrics setting changed: start over for the song that's on.
    pub(super) fn reset_lyrics(&mut self) {
        self.lyrics.restart(self.store.s.lyrics);
        self.follow_song(Instant::now());
    }

    /// Moves this song's lyrics `delta` seconds later (or earlier); `reset` puts them back on time.
    pub(super) fn nudge_lyrics(&mut self, delta: f64, reset: bool) {
        if !self.lyrics.nudge(&mut self.store.s.lyrics_offsets, delta, reset) {
            return;
        }
        // several clicks in a row are one write
        self.save_soon(800);
        self.push_lyrics();
        self.update_pill_lyric(Instant::now());
    }

    /// The city or unit changed: the old reading goes, a new one is fetched now.
    pub(super) fn reset_weather(&mut self) {
        self.weather.reset(Instant::now());
        self.push_island();
        self.push_settings();
    }
}
