//! App notifications from Windows' notification listener.

use super::*;
use crate::features::notifications::Incoming;

impl AppController {
    pub(super) fn on_notify_event(&mut self, ev: AppEvent) {
        match ev {
            AppEvent::AppNotification { app, aumid, title, body, icon } => {
                let note = Incoming { app, aumid, title, body, icon };
                let accent = self.accent();
                if let Some(toast) = self.notes.receive(note, &self.store.s, accent) {
                    self.post_toast(toast);
                }
            }
            AppEvent::NotifyStatus(st) => {
                self.notes.set_status(st);
                self.push_settings();
            }
            _ => {}
        }
    }
}
