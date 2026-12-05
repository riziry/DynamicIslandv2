//! Privacy dots: which apps use the camera and the microphone (the watcher is
//! `services::privacy`), and the note when one starts.
//!
//! Owns the last reading.

use crate::features::toasts::{ToastEvent, PRI_SYSTEM};
use crate::services::privacy::PrivacyState;
use crate::theme::ThemeTokens;

/// "Camera on · Used by Zoom" (or the microphone).
#[derive(Debug, PartialEq, Eq)]
pub struct PrivacyNote {
    pub camera: bool,
    pub with_mic: bool,
    pub apps: Vec<String>,
}

#[derive(Default)]
pub struct PrivacyDots {
    /// None until the first reading
    state: Option<PrivacyState>,
}

impl PrivacyDots {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes a new reading. Returns a note when an app started using the camera or the microphone
    /// (the camera, which usually brings the mic along, wins). The first reading is the state the
    /// app started in, not something that just happened: no note.
    pub fn apply(&mut self, p: PrivacyState) -> Option<PrivacyNote> {
        let old = self.state.replace(p.clone())?;
        let new_cam: Vec<String> = p.camera.iter().filter(|a| !old.camera.contains(a)).cloned().collect();
        let new_mic: Vec<String> = p.mic.iter().filter(|a| !old.mic.contains(a)).cloned().collect();
        if !new_cam.is_empty() {
            let with_mic = new_cam.iter().any(|a| p.mic.contains(a));
            Some(PrivacyNote { camera: true, with_mic, apps: new_cam })
        } else if !new_mic.is_empty() {
            Some(PrivacyNote { camera: false, with_mic: true, apps: new_mic })
        } else {
            None
        }
    }

    /// (camera in use, microphone in use), for the dots; both off when the setting is off.
    pub fn dots(&self, enabled: bool) -> (bool, bool) {
        match (&self.state, enabled) {
            (Some(p), true) => (!p.camera.is_empty(), !p.mic.is_empty()),
            _ => (false, false),
        }
    }
}

impl PrivacyNote {
    pub fn toast(&self, t: &ThemeTokens, duration_ms: u64) -> ToastEvent {
        let (glyph, accent, title) = if self.camera {
            (
                "\u{E714}",
                t.green.to_qml(),
                if self.with_mic { "Camera and microphone on" } else { "Camera on" },
            )
        } else {
            ("\u{E720}", t.orange.to_qml(), "Microphone on")
        };
        ToastEvent::system("privacy", PRI_SYSTEM, duration_ms)
            .queueable()
            .glyph(glyph)
            .accent(accent)
            .title(title)
            .subtitle(format!("Used by {}", self.apps.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(cam: &[&str], mic: &[&str]) -> PrivacyState {
        PrivacyState {
            camera: cam.iter().map(|s| s.to_string()).collect(),
            mic: mic.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn first_reading_is_quiet_then_new_users_are_told() {
        let mut d = PrivacyDots::new();
        assert_eq!(d.apply(st(&[], &["Zoom"])), None);
        assert_eq!(d.dots(true), (false, true));
        assert_eq!(d.dots(false), (false, false));
        let n = d.apply(st(&["Zoom"], &["Zoom", "Teams"])).unwrap();
        assert!(n.camera && n.with_mic);
        assert_eq!(n.apps, vec!["Zoom".to_string()]);
        assert_eq!(d.apply(st(&["Zoom"], &["Zoom"])), None);
    }
}
