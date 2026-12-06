//! App notifications (from Windows' notification listener): which ones show, which are muted,
//! what Do Not Disturb held back, and the listener's status for Settings.
//!
//! Owns the listener status, the count held during Do Not Disturb, and the icon revision.

use crate::features::toasts::{ToastAction, ToastEvent, PRI_NOTIFICATION, PRI_SYSTEM};
use crate::gfx::BgraImage;
use crate::qt;
use crate::store::AppSettings;
use std::sync::Arc;

/// One notification as the listener reported it.
pub struct Incoming {
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    pub icon: Option<BgraImage>,
}

pub struct Notifications {
    /// "checking" | "ok" | "denied" | … (Settings → Notifications)
    status: String,
    /// notifications held while Do Not Disturb was on (told when it goes off)
    dnd_missed: u32,
    /// bumped per icon, so each notification's icon has its own image key
    icon_rev: u64,
}

/// Whether `app` matches one of the muted names (case-insensitive, part of the name is enough).
pub fn is_muted(app: &str, muted: &[String]) -> bool {
    let low = app.to_ascii_lowercase();
    muted.iter().any(|m| {
        let mt = m.trim().to_ascii_lowercase();
        !mt.is_empty() && low.contains(&mt)
    })
}

impl Notifications {
    pub fn new() -> Self {
        Self { status: "checking".to_string(), dnd_missed: 0, icon_rev: 0 }
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn set_status(&mut self, st: String) {
        self.status = st;
    }

    /// The toast for a notification, or None when it shouldn't show: app notifications off, the
    /// app muted, or Do Not Disturb on (then it's counted). The icon goes to the image store.
    pub fn receive(&mut self, n: Incoming, s: &AppSettings, accent: String) -> Option<ToastEvent> {
        if !s.ev_apps || is_muted(&n.app, &s.notify_muted) {
            return None;
        }
        if s.do_not_disturb {
            self.dnd_missed += 1;
            return None;
        }
        let mut icon_url = String::new();
        if let Some(img) = n.icon {
            self.icon_rev = self.icon_rev.wrapping_add(1);
            let k = format!("event_icon/{}", self.icon_rev);
            qt::set_image(k.clone(), Arc::new(img));
            icon_url = format!("image://flux/{}", k);
        }
        let (shown_title, shown_body) = if s.notify_show_text {
            (n.title, n.body)
        } else {
            (n.app.clone(), "New notification".to_string())
        };
        let key = format!("app:{}", if n.aumid.is_empty() { n.app.as_str() } else { n.aumid.as_str() });
        Some(
            ToastEvent::new(key, "notify", PRI_NOTIFICATION, s.app_notify_ms.max(1500) as u64)
                .queueable()
                .glyph("\u{EA8F}")
                .accent(accent)
                .title(shown_title)
                .body(shown_body)
                .app_name(n.app.clone())
                .icon(icon_url)
                .on_click(ToastAction::OpenApp { aumid: n.aumid, app: n.app }),
        )
    }

    /// Do Not Disturb went on or off: the toast saying so (off: how many were held back).
    pub fn dnd_toast(&mut self, on: bool, accent: String) -> ToastEvent {
        let missed = std::mem::take(&mut self.dnd_missed);
        if on {
            return ToastEvent::system("dnd", PRI_SYSTEM, 2600)
                .glyph("\u{E708}")
                .accent(accent)
                .title("Do not disturb")
                .subtitle("App notifications are held until you turn it off");
        }
        let sub = if missed == 0 {
            "Nothing came in".to_string()
        } else {
            format!(
                "{} notification{} while you were away · they're in the Windows notification centre",
                missed,
                if missed == 1 { "" } else { "s" }
            )
        };
        ToastEvent::system("dnd", PRI_SYSTEM, 4000)
            .glyph("\u{E708}")
            .accent(accent)
            .title("Do not disturb off")
            .subtitle(sub)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(app: &str) -> Incoming {
        Incoming { app: app.into(), aumid: String::new(), title: "t".into(), body: "b".into(), icon: None }
    }

    #[test]
    fn muted_apps_and_dnd_hold_notifications_back() {
        let mut s = AppSettings::default();
        s.ev_apps = true;
        s.notify_muted = vec![" disc ".into()];
        let mut n = Notifications::new();
        assert!(n.receive(note("Discord"), &s, String::new()).is_none());
        assert!(n.receive(note("Slack"), &s, String::new()).is_some());
        s.do_not_disturb = true;
        assert!(n.receive(note("Slack"), &s, String::new()).is_none());
        assert!(n.receive(note("Slack"), &s, String::new()).is_none());
        let off = n.dnd_toast(false, String::new());
        assert!(off.subtitle.starts_with("2 notifications"));
    }
}
