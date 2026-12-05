//! Media events: the player's snapshot, session count, and lyrics loaded.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn on_media_event(&mut self, ev: AppEvent) {
        let now = Instant::now();
        match ev {
            AppEvent::MediaUpdated(snap) => {
                let was_playing = self.media.playing;
                if was_playing && !snap.playing {
                    self.media_paused_at = Some(now);
                } else if snap.playing {
                    self.media_paused_at = None;
                }

                let new_track_key = format!("{}|{}", snap.title, snap.artist);
                let track_changed = self.media_init
                    && snap.playing
                    && !snap.title.is_empty()
                    && new_track_key != self.last_track_key;
                if !snap.title.is_empty() {
                    self.last_track_key = new_track_key;
                }
                self.media_init = true;

                // Only publish artwork when it actually changed. The media service re-sends the same
                // cached Arc on every refresh (~1 Hz); bumping the revision each time made QML reload
                // the album art image over and over.
                let art_changed = match (&snap.art, &self.media.art) {
                    (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                    (None, None) => false,
                    _ => true,
                };
                if art_changed {
                    if let Some(art) = &snap.art {
                        self.media_art_rev = self.media_art_rev.wrapping_add(1);
                        qt::set_image("media_art", art.clone());
                    }
                    if let Some(amb) = &snap.ambient_art {
                        qt::set_image("media_ambient", amb.clone());
                    }
                }
                // The service re-sends a snapshot about once a second even when nothing changed.
                // Keep the fresh timeline, but only re-publish (the whole island slice included)
                // when something visible moved: a jump in position (seek) counts, steady playback
                // doesn't since the UI interpolates it.
                let visible_changed = {
                    let o = &self.media;
                    let n = &snap;
                    let expected_pos = self.interpolated_media_pos(now);
                    art_changed
                        || o.has_session != n.has_session
                        || o.session_count != n.session_count
                        || o.has_media != n.has_media
                        || o.playing != n.playing
                        || o.title != n.title
                        || o.artist != n.artist
                        || o.source_name != n.source_name
                        || o.art_color != n.art_color
                        || o.position_estimated != n.position_estimated
                        || (o.duration_secs - n.duration_secs).abs() > 0.5
                        || (n.position_secs - expected_pos).abs() > 1.5
                };
                self.media = snap;
                if visible_changed {
                    self.push_media();
                    self.push_island();
                }

                if track_changed && self.store.s.ev_track && !self.expanded {
                    let dur = self.store.s.track_ms.max(1500) as u64;
                    let icon_url = if self.media.art.is_some() {
                        format!("image://di/media_art?v={}", self.media_art_rev)
                    } else {
                        String::new()
                    };
                    self.post_toast(ToastEvent {
                        key: "track".into(),
                        kind: "track".into(),
                        priority: PRI_TRACK,
                        queueable: false,
                        duration_ms: dur,
                        glyph: "\u{E8D6}".into(),
                        accent: self.media.art_color.to_qml(),
                        title: self.media.title.clone(),
                        subtitle: self.media.artist.clone(),
                        body: String::new(),
                        app_name: String::new(),
                        value: 0.0,
                        value_text: String::new(),
                        interactive_slider: String::new(),
                        icon_url,
                        count: 1,
                        started_at: now,
                        remain_ms: dur,
                        click_action: ToastAction::OpenPage("media"),
                    });
                }
            }
            AppEvent::MediaSessionsCount(cnt) => {
                self.media.session_count = cnt;
                self.push_media();
            }
            AppEvent::LyricsLoaded { gen, res } => {
                if gen != self.lyrics_gen {
                    return;
                }
                self.lyrics_loading = false;
                match res {
                    Ok(l) => {
                        // a day of listening is a few hundred songs: start over rather than grow
                        if self.lyrics_cache.len() >= 300 {
                            self.lyrics_cache.clear();
                        }
                        self.lyrics_cache.insert(self.lyrics_key.clone(), l.clone());
                        self.set_lyrics(l);
                    }
                    Err(e) => {
                        // try again later while the same song is on
                        self.lyrics_state = "error";
                        self.lyrics_error = e;
                        self.lyrics_due = Some(now + Duration::from_secs(45));
                    }
                }
                self.push_lyrics();
                self.push_island();
            }
            _ => {}
        }
    }
}
