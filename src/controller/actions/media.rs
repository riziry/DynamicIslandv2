//! Media controls, the Media page volume row and the lyrics view.

use super::*;

impl AppController {
    pub(super) fn act_media(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            // Media page volume row (no OSD: the slider itself is the feedback)
            "media:setVolume" => {
                let frac = val_f64(&payload, 0.5).clamp(0.0, 1.0);
                self.svc.quiet_osd(now, 400);
                if let Some(a) = &mut self.svc.audio {
                    a.set_level(frac as f32);
                }
                self.push_media();
            }
            "media:toggleMute" => {
                self.svc.quiet_osd(now, 400);
                if let Some(a) = &mut self.svc.audio {
                    a.toggle_mute();
                }
                self.push_media();
            }
            "media:playPause" => self.svc.play_pause(),
            "media:prev" => {
                if let Some(ms) = &self.svc.media {
                    ms.prev();
                }
            }
            "media:next" => {
                if let Some(ms) = &self.svc.media {
                    ms.next();
                }
            }
            "media:seek" => {
                let frac = val_f64(&payload, 0.0).clamp(0.0, 1.0);
                if self.media.seek(frac, now) {
                    if let Some(ms) = &self.svc.media {
                        ms.seek(frac);
                    }
                    self.push_media();
                }
            }
            "media:nextSession" => {
                if let Some(ms) = &self.svc.media {
                    ms.cycle_session();
                }
            }
            // Lyrics view: this song's words a little later (+) or earlier (−), or back on time
            "lyrics:nudge" => {
                let delta = val_f64(&payload, 0.0).clamp(-5.0, 5.0);
                self.nudge_lyrics(delta, false);
            }
            "lyrics:nudgeReset" => self.nudge_lyrics(0.0, true),
            _ => {}
        }
    }
}
