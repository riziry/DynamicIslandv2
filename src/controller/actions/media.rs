//! Media controls, the Media page volume row and the lyrics view.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn act_media(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            // Media page volume row (no OSD: the slider itself is the feedback)
            "media:setVolume" => {
                let frac = val_f64(&payload, 0.5).clamp(0.0, 1.0);
                self.suppress_osd_until = now + Duration::from_millis(400);
                if let Some(a) = &mut self.audio {
                    a.set_level(frac as f32);
                }
                self.push_media();
            }
            "media:toggleMute" => {
                self.suppress_osd_until = now + Duration::from_millis(400);
                if let Some(a) = &mut self.audio {
                    a.toggle_mute();
                }
                self.push_media();
            }
            // ================================================================
            // Media Controls
            // ================================================================
            "media:playPause" => {
                if let Some(ms) = &self.media_svc {
                    ms.play_pause();
                }
            }
            "media:prev" => {
                if let Some(ms) = &self.media_svc {
                    ms.prev();
                }
            }
            "media:next" => {
                if let Some(ms) = &self.media_svc {
                    ms.next();
                }
            }
            "media:seek" => {
                let frac = val_f64(&payload, 0.0).clamp(0.0, 1.0);
                if self.media.duration_secs > 0.5 {
                    self.media.position_secs = frac * self.media.duration_secs;
                    self.media.timeline_at = now;
                    if let Some(ms) = &self.media_svc {
                        ms.seek(frac);
                    }
                    self.push_media();
                }
            }
            "media:nextSession" => {
                if let Some(ms) = &self.media_svc {
                    ms.cycle_session();
                }
            }

            // Lyrics view: this song's words a little later (+) or earlier (−), or back on time
            "lyrics:nudge" => {
                let delta = val_f64(&payload, 0.0).clamp(-5.0, 5.0);
                self.nudge_lyrics(delta, false);
            }
            "lyrics:nudgeReset" => {
                self.nudge_lyrics(0.0, true);
            }
            _ => {}
        }
    }
}
