//! Media slice: the playing song, its interpolated position, and the resume point.

use super::*;

impl AppController {
    pub fn interpolated_media_pos(&self, now: Instant) -> f64 {
        if !self.media.playing {
            return self.media.position_secs.max(0.0);
        }
        let el = now
            .saturating_duration_since(self.media.timeline_at)
            .as_secs_f64();
        let pos = self.media.position_secs + el;
        if self.media.duration_secs > 0.0 {
            pos.min(self.media.duration_secs).max(0.0)
        } else {
            pos.max(0.0)
        }
    }

    pub fn push_media(&self) {
        let now = Instant::now();
        let pos = self.interpolated_media_pos(now);
        let dur = self.media.duration_secs.max(0.0);
        let frac = if dur > 0.5 {
            (pos / dur).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // No reported length, but we timed this track from its start: show the running time.
        let estimated = dur <= 0.5 && self.media.position_estimated;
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

        qt::set_slice(
            SliceId::Media,
            &json!({
                "hasSession": self.media.has_session,
                "sessionCount": self.media.session_count,
                "hasMedia": self.media.has_media,
                "playing": self.media.playing,
                "title": if self.media.title.is_empty() { "Untitled".to_string() } else { self.media.title.clone() },
                "artist": self.media.artist,
                "sourceName": if self.media.source_name.is_empty() { "Media".to_string() } else { self.media.source_name.clone() },
                "artUrl": if self.media.art.is_some() { format!("image://di/media_art?v={}", self.media_art_rev) } else { String::new() },
                "ambientUrl": if self.media.ambient_art.is_some() { format!("image://di/media_ambient?v={}", self.media_art_rev) } else { String::new() },
                "artColor": self.media.art_color.to_qml(),
                "durationSecs": dur,
                "positionSecs": pos,
                "progress": frac,
                "elapsedText": elapsed_txt,
                "remainText": remain_txt,
                "timelineKnown": dur > 0.5,
                "volume": self.audio.as_ref().map(|a| a.level as f64).unwrap_or(0.5),
                "muted": self.audio.as_ref().map(|a| a.muted).unwrap_or(false),
                "volumeAvailable": self.audio.as_ref().map(|a| a.available).unwrap_or(false),
                "timelineEstimated": estimated,
                "waveformMode": self.store.s.waveform,
            }),
        );
    }

    /// On quit: where the song is, so a restart mid-song carries on from there while the player
    /// reports no timeline (see `media::ResumePoint`).
    pub fn save_media_resume(&self) {
        let m = &self.media;
        if m.has_session && m.has_media && !m.title.is_empty() && m.duration_secs > 1.0 {
            crate::services::media::save_resume(
                &m.title,
                &m.artist,
                self.interpolated_media_pos(Instant::now()),
                m.duration_secs,
                m.playing,
            );
        }
    }

}
