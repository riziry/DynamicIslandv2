//! Media events: the player's snapshot, session count, and lyrics loaded.

use super::*;

impl AppController {
    pub(super) fn on_media_event(&mut self, ev: AppEvent) {
        let now = Instant::now();
        match ev {
            AppEvent::MediaUpdated(snap) => {
                let change = self.media.apply(snap, now);
                if change.visible {
                    self.push_media();
                    self.push_island();
                }
                if change.new_track && self.store.s.ev_track && !self.shell.expanded {
                    let toast = self.media.track_toast(self.store.s.track_ms.max(1500) as u64);
                    self.post_toast(toast);
                }
            }
            AppEvent::MediaSessionsCount(cnt) => {
                self.media.set_session_count(cnt);
                self.push_media();
            }
            AppEvent::LyricsLoaded { gen, res } => {
                if self.lyrics.on_loaded(gen, res, now) {
                    self.push_lyrics();
                    self.push_island();
                }
            }
            _ => {}
        }
    }
}
