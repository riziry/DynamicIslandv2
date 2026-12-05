//! Quick toggles that touch Windows state: Caffeine (keep awake) and Do Not Disturb.

use super::*;

impl AppController {
    pub fn set_caffeine(&mut self, on: bool) {
        self.caffeine = on;
        set_caffeine_execution_state(on);
        // remembered: a restart or an update keeps the PC awake if it was
        if self.store.s.caffeine != on {
            self.store.s.caffeine = on;
            self.store.save_settings();
        }
        qt::sync_tray(self.store.s.do_not_disturb, self.caffeine);
        let t = self.tokens();
        self.post_toast(ToastEvent {
            key: "caffeine".into(),
            kind: "system".into(),
            priority: PRI_SYSTEM,
            queueable: false,
            duration_ms: 2200,
            glyph: "\u{E706}".into(),
            accent: if on {
                t.orange.to_qml()
            } else {
                t.raised.to_qml()
            },
            title: if on {
                "Caffeine on".into()
            } else {
                "Caffeine off".into()
            },
            subtitle: if on {
                "Your PC and screen stay awake".into()
            } else {
                "Sleep settings are back to normal".into()
            },
            body: String::new(),
            app_name: String::new(),
            value: 0.0,
            value_text: String::new(),
            interactive_slider: String::new(),
            icon_url: String::new(),
            count: 1,
            started_at: Instant::now(),
            remain_ms: 2200,
            click_action: ToastAction::None,
        });
        self.push_island();
    }

    pub fn set_do_not_disturb(&mut self, on: bool) {
        self.store.s.do_not_disturb = on;
        self.store.save_settings();
        qt::sync_tray(on, self.caffeine);
        let acc = self.tokens().accent.to_qml();
        if on {
            self.dnd_missed = 0;
            self.post_toast(ToastEvent {
                key: "dnd".into(),
                kind: "system".into(),
                priority: PRI_SYSTEM,
                queueable: false,
                duration_ms: 2600,
                glyph: "\u{E708}".into(),
                accent: acc,
                title: "Do not disturb".into(),
                subtitle: "App notifications are held until you turn it off".into(),
                body: String::new(),
                app_name: String::new(),
                value: 0.0,
                value_text: String::new(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: Instant::now(),
                remain_ms: 2600,
                click_action: ToastAction::None,
            });
        } else {
            let missed = self.dnd_missed;
            self.dnd_missed = 0;
            let sub = if missed == 0 {
                "Nothing came in".to_string()
            } else {
                format!(
                    "{} notification{} while you were away · they're in the Windows notification centre",
                    missed,
                    if missed == 1 { "" } else { "s" }
                )
            };
            self.post_toast(ToastEvent {
                key: "dnd".into(),
                kind: "system".into(),
                priority: PRI_SYSTEM,
                queueable: false,
                duration_ms: 4000,
                glyph: "\u{E708}".into(),
                accent: acc,
                title: "Do not disturb off".into(),
                subtitle: sub,
                body: String::new(),
                app_name: String::new(),
                value: 0.0,
                value_text: String::new(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: Instant::now(),
                remain_ms: 4000,
                click_action: ToastAction::None,
            });
        }
        self.push_settings();
        self.push_island();
    }

}
