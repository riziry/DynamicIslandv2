//! Quick toggles that touch Windows state: Caffeine (keep awake) and Do Not Disturb.

use super::*;
use crate::features::toggles::caffeine_toast;
use crate::services::power_sys::set_caffeine_execution_state;

impl AppController {
    pub fn set_caffeine(&mut self, on: bool) {
        self.toggles.set_caffeine(on);
        set_caffeine_execution_state(on);
        // remembered: a restart or an update keeps the PC awake if it was
        if self.store.s.caffeine != on {
            self.store.s.caffeine = on;
            self.store.save_settings();
        }
        qt::sync_tray(self.store.s.do_not_disturb, on);
        let toast = caffeine_toast(on, &self.tokens());
        self.post_toast(toast);
        self.push_island();
    }

    pub fn set_do_not_disturb(&mut self, on: bool) {
        self.store.s.do_not_disturb = on;
        self.store.save_settings();
        qt::sync_tray(on, self.toggles.caffeine());
        let accent = self.accent();
        let toast = self.notes.dnd_toast(on, accent);
        self.post_toast(toast);
        self.push_settings();
        self.push_island();
    }
}
