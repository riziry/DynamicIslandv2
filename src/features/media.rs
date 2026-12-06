//! The playing song as the island sees it: the media service's latest snapshot, the position
//! between its reports, whether music holds the closed pill, the artwork revision, and the Media
//! slice.
//!
//! Owns the snapshot and its bookkeeping. The media service (play / pause / seek on the player)
//! stays with the caller.

use crate::features::toasts::{ToastAction, ToastEvent, PRI_TRACK};
use crate::physics::fmt_seconds;
use crate::qt;
use crate::services::media::MediaSnapshot;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a pause keeps the music on the closed pill before the island goes back to normal
/// (long enough to ride out the "paused" blip some players send between tracks).
pub const MEDIA_PAUSE_GRACE: Duration = Duration::from_secs(2);

/// The volume row on the Media page (from the audio service).
pub struct Volume {
    pub level: f64,
    pub muted: bool,
    pub available: bool,
}

/// What a new snapshot changed.
pub struct MediaChange {
    /// something on screen moved (title, state, artwork, a seek …): re-publish
    pub visible: bool,
    /// a different song started playing (the track toast)
    pub new_track: bool,
}

pub struct MediaState {
    snap: MediaSnapshot,
    /// a snapshot arrived before (the first one is the state we started in, not a track change)
    seen: bool,
    last_track_key: String,
    paused_at: Option<Instant>,
    /// bumped when the artwork changes, so QML reloads the image
    art_rev: u64,
    /// Home's now-playing card is pushed at ~4 Hz, not per tick
    home_pushed_at: Instant,
}

impl MediaState {
    pub fn new(now: Instant) -> Self {
        Self {
            snap: MediaSnapshot::default(),
            seen: false,
            last_track_key: String::new(),
            paused_at: None,
            art_rev: 0,
            home_pushed_at: now,
        }
    }

    pub fn snap(&self) -> &MediaSnapshot {
        &self.snap
    }

    pub fn playing(&self) -> bool {
        self.snap.playing
    }

    pub fn has_session(&self) -> bool {
        self.snap.has_session
    }

    /// Something with a title is loaded in a player.
    pub fn has_song(&self) -> bool {
        self.snap.has_session && self.snap.has_media && !self.snap.title.is_empty()
    }

    /// Where the song is now: the last report carried forward while it plays.
    pub fn position(&self, now: Instant) -> f64 {
        let m = &self.snap;
        if !m.playing {
            return m.position_secs.max(0.0);
        }
        let el = now.saturating_duration_since(m.timeline_at).as_secs_f64();
        let pos = m.position_secs + el;
        if m.duration_secs > 0.0 {
            pos.min(m.duration_secs).max(0.0)
        } else {
            pos.max(0.0)
        }
    }

    /// Music owns the closed pill only while it plays. Paused or stopped, the island goes back to
    /// normal after a short grace (some players report a pause for a moment between tracks, which
    /// shouldn't flicker the pill); the song stays on Home's "Now" card to resume from.
    pub fn on_pill(&self, now: Instant) -> bool {
        if !self.snap.has_session || !self.snap.has_media {
            return false;
        }
        if self.snap.playing {
            return true;
        }
        self.paused_at
            .is_some_and(|at| now.saturating_duration_since(at) < MEDIA_PAUSE_GRACE)
    }

    /// The pause grace just ran out (the pill goes back to normal): true once.
    pub fn pause_grace_ended(&mut self, now: Instant) -> bool {
        match self.paused_at {
            Some(at) if now.saturating_duration_since(at) >= MEDIA_PAUSE_GRACE => {
                self.paused_at = None;
                true
            }
            _ => false,
        }
    }

    /// Takes a fresh snapshot from the media service. The service re-sends one about once a
    /// second even when nothing changed: the fresh timeline is kept, but `visible` says only
    /// whether something on screen moved (a seek counts, steady playback doesn't: the UI carries
    /// the position forward itself). New artwork goes to the image store here.
    pub fn apply(&mut self, snap: MediaSnapshot, now: Instant) -> MediaChange {
        if self.snap.playing && !snap.playing {
            self.paused_at = Some(now);
        } else if snap.playing {
            self.paused_at = None;
        }

        let track_key = format!("{}|{}", snap.title, snap.artist);
        let new_track =
            self.seen && snap.playing && !snap.title.is_empty() && track_key != self.last_track_key;
        if !snap.title.is_empty() {
            self.last_track_key = track_key;
        }
        self.seen = true;

        // The service re-sends the same cached Arc on every refresh: only a different image is new
        // artwork (bumping the revision each time made QML reload the album art over and over).
        let art_changed = match (&snap.art, &self.snap.art) {
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
            (None, None) => false,
            _ => true,
        };
        if art_changed {
            if let Some(art) = &snap.art {
                self.art_rev = self.art_rev.wrapping_add(1);
                qt::set_image("media_art", art.clone());
            }
            if let Some(amb) = &snap.ambient_art {
                qt::set_image("media_ambient", amb.clone());
            }
        }

        let o = &self.snap;
        let n = &snap;
        let expected_pos = self.position(now);
        let visible = art_changed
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
            || (n.position_secs - expected_pos).abs() > 1.5;
        self.snap = snap;
        MediaChange { visible, new_track }
    }

    pub fn set_session_count(&mut self, n: usize) {
        self.snap.session_count = n;
    }

    /// Moves the position to `frac` of the song right away (the player follows). False when the
    /// song's length is unknown (nothing to seek in).
    pub fn seek(&mut self, frac: f64, now: Instant) -> bool {
        if self.snap.duration_secs <= 0.5 {
            return false;
        }
        self.snap.position_secs = frac * self.snap.duration_secs;
        self.snap.timeline_at = now;
        true
    }

    /// Home shows the song's progress: ~4 pushes a second are enough.
    pub fn home_push_due(&mut self, now: Instant) -> bool {
        if now.saturating_duration_since(self.home_pushed_at) >= Duration::from_millis(250) {
            self.home_pushed_at = now;
            return true;
        }
        false
    }

    pub fn art_url(&self) -> String {
        if self.snap.art.is_some() {
            format!("image://flux/media_art?v={}", self.art_rev)
        } else {
            String::new()
        }
    }

    pub fn art_color(&self) -> String {
        self.snap.art_color.to_qml()
    }

    /// "title|artist" of the song loaded (lyrics follow it), "" when there is none.
    pub fn song_key(&self) -> String {
        let m = &self.snap;
        if m.has_session && m.has_media && !m.title.trim().is_empty() {
            format!("{}|{}", m.title.trim(), m.artist.trim())
        } else {
            String::new()
        }
    }

    /// The Media slice.
    pub fn slice(&self, now: Instant, vol: Volume, waveform: i32) -> Value {
        let m = &self.snap;
        let pos = self.position(now);
        let dur = m.duration_secs.max(0.0);
        let frac = if dur > 0.5 { (pos / dur).clamp(0.0, 1.0) } else { 0.0 };
        // No reported length, but we timed this track from its start: show the running time.
        let estimated = dur <= 0.5 && m.position_estimated;
        let elapsed_txt = if dur > 0.5 || estimated {
            fmt_seconds(pos)
        } else {
            "--:--".to_string()
        };
        let remain_txt = if dur > 0.5 {
            format!("-{}", fmt_seconds((dur - pos).max(0.0)))
        } else {
            "--:--".to_string()
        };
        json!({
            "hasSession": m.has_session,
            "sessionCount": m.session_count,
            "hasMedia": m.has_media,
            "playing": m.playing,
            "title": if m.title.is_empty() { "Untitled".to_string() } else { m.title.clone() },
            "artist": m.artist,
            "sourceName": if m.source_name.is_empty() { "Media".to_string() } else { m.source_name.clone() },
            "artUrl": self.art_url(),
            "ambientUrl": if m.ambient_art.is_some() { format!("image://flux/media_ambient?v={}", self.art_rev) } else { String::new() },
            "artColor": m.art_color.to_qml(),
            "durationSecs": dur,
            "positionSecs": pos,
            "progress": frac,
            "elapsedText": elapsed_txt,
            "remainText": remain_txt,
            "timelineKnown": dur > 0.5,
            "volume": vol.level,
            "muted": vol.muted,
            "volumeAvailable": vol.available,
            "timelineEstimated": estimated,
            "waveformMode": waveform,
        })
    }

    /// Home's "Now" card for the song (None when nothing with a title is loaded).
    pub fn now_card(&self, now: Instant) -> Option<Value> {
        if !self.has_song() {
            return None;
        }
        let m = &self.snap;
        let prog = if m.duration_secs > 0.5 {
            (self.position(now) / m.duration_secs).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Some(json!({
            "kind": "media",
            "page": "media",
            "glyph": if m.playing { "\u{E768}" } else { "\u{E769}" },
            "title": m.title,
            "sub": format!(
                "{}{}",
                if m.playing { "Now playing" } else { "Paused" },
                if m.artist.is_empty() { String::new() } else { format!(" · {}", m.artist) }
            ),
            "progress": prog,
            "showProgress": m.duration_secs > 0.5,
            "artUrl": self.art_url(),
            "barColor": m.art_color.to_qml(),
            "quickAction": "media:playPause",
            "quickGlyph": if m.playing { "pause" } else { "play" },
        }))
    }

    /// The "now playing" toast for a new song.
    pub fn track_toast(&self, duration_ms: u64) -> ToastEvent {
        ToastEvent::new("track", "track", PRI_TRACK, duration_ms)
            .glyph("\u{E8D6}")
            .accent(self.art_color())
            .title(self.snap.title.clone())
            .subtitle(self.snap.artist.clone())
            .icon(self.art_url())
            .on_click(ToastAction::OpenPage("media"))
    }

    /// On quit: where the song is, so a restart mid-song carries on from there while the player
    /// reports no timeline (see `services::media::ResumePoint`).
    pub fn save_resume(&self, now: Instant) {
        let m = &self.snap;
        if m.has_session && m.has_media && !m.title.is_empty() && m.duration_secs > 1.0 {
            crate::services::media::save_resume(
                &m.title,
                &m.artist,
                self.position(now),
                m.duration_secs,
                m.playing,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str, playing: bool, at: Instant) -> MediaSnapshot {
        MediaSnapshot {
            has_session: true,
            has_media: true,
            playing,
            title: title.into(),
            duration_secs: 200.0,
            position_secs: 10.0,
            timeline_at: at,
            ..MediaSnapshot::default()
        }
    }

    #[test]
    fn the_first_song_is_not_a_track_change_the_next_is() {
        let t0 = Instant::now();
        let mut m = MediaState::new(t0);
        assert!(!m.apply(song("A", true, t0), t0).new_track);
        assert!(!m.apply(song("A", true, t0), t0).new_track);
        assert!(m.apply(song("B", true, t0), t0).new_track);
    }

    #[test]
    fn steady_playback_is_not_a_visible_change_a_seek_is() {
        let t0 = Instant::now();
        let mut m = MediaState::new(t0);
        m.apply(song("A", true, t0), t0);
        let t1 = t0 + Duration::from_secs(1);
        let mut s = song("A", true, t1);
        s.position_secs = 11.0;
        assert!(!m.apply(s.clone(), t1).visible);
        s.position_secs = 90.0;
        assert!(m.apply(s, t1).visible);
    }

    #[test]
    fn a_pause_keeps_the_pill_for_the_grace_only() {
        let t0 = Instant::now();
        let mut m = MediaState::new(t0);
        m.apply(song("A", true, t0), t0);
        m.apply(song("A", false, t0), t0);
        assert!(m.on_pill(t0 + Duration::from_millis(500)));
        let later = t0 + MEDIA_PAUSE_GRACE + Duration::from_millis(1);
        assert!(!m.on_pill(later));
        assert!(m.pause_grace_ended(later));
        assert!(!m.pause_grace_ended(later));
    }
}
