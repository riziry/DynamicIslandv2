//! Volume / brightness OSDs and battery events.

use super::*;

impl AppController {
    pub fn show_volume_osd(&mut self, level: f32, muted: bool) {
        let pct = (level * 100.0).round() as i32;
        let glyph = if muted || pct <= 0 {
            "\u{E74F}"
        } else if pct <= 33 {
            "\u{E993}"
        } else if pct <= 66 {
            "\u{E994}"
        } else {
            "\u{E995}"
        };
        let dur = self.store.s.osd_ms.max(800) as u64;
        let acc = self.tokens().accent.to_qml();
        self.post_toast(ToastEvent {
            key: "osd-volume".into(),
            kind: "osd".into(),
            priority: PRI_OSD,
            queueable: false,
            duration_ms: dur,
            glyph: glyph.into(),
            accent: acc,
            title: "Volume".into(),
            subtitle: String::new(),
            body: String::new(),
            app_name: String::new(),
            value: if muted { 0.0 } else { level as f64 },
            value_text: if muted {
                "—".into()
            } else {
                pct.to_string()
            },
            interactive_slider: "volume".into(),
            icon_url: String::new(),
            count: 1,
            started_at: Instant::now(),
            remain_ms: dur,
            click_action: ToastAction::None,
        });
    }

    pub fn show_brightness_osd(&mut self, pct: i32) {
        let p = pct.clamp(0, 100);
        let dur = self.store.s.osd_ms.max(800) as u64;
        let acc = self.tokens().accent.to_qml();
        self.post_toast(ToastEvent {
            key: "osd-brightness".into(),
            kind: "osd".into(),
            priority: PRI_OSD,
            queueable: false,
            duration_ms: dur,
            glyph: "\u{E706}".into(),
            accent: acc,
            title: "Brightness".into(),
            subtitle: String::new(),
            body: String::new(),
            app_name: String::new(),
            value: (p as f64) / 100.0,
            value_text: p.to_string(),
            interactive_slider: "brightness".into(),
            icon_url: String::new(),
            count: 1,
            started_at: Instant::now(),
            remain_ms: dur,
            click_action: ToastAction::None,
        });
    }

    pub fn check_battery_events(&mut self, from_broadcast: bool) {
        let b = query_battery();
        let prev = self.battery;
        self.battery = b;
        if b.no_battery {
            return;
        }
        let now = Instant::now();
        let t = self.tokens();

        if let Some(was_ac) = self.last_ac_online {
            if was_ac != b.ac_online {
                self.last_ac_online = Some(b.ac_online);
                if b.ac_online {
                    self.low_batt_warned = false;
                    self.crit_batt_warned = false;
                }
                if self.store.s.ev_charging {
                    if b.ac_online {
                        self.post_toast(ToastEvent {
                            key: "power".into(),
                            kind: "charging".into(),
                            priority: PRI_CHARGING,
                            queueable: false,
                            duration_ms: 3200,
                            glyph: "\u{E945}".into(),
                            accent: t.green.to_qml(),
                            title: "Charging".into(),
                            subtitle: String::new(),
                            body: String::new(),
                            app_name: String::new(),
                            value: (b.percent as f64) / 100.0,
                            value_text: format!("{}%", b.percent),
                            interactive_slider: String::new(),
                            icon_url: String::new(),
                            count: 1,
                            started_at: now,
                            remain_ms: 3200,
                            click_action: ToastAction::None,
                        });
                    } else {
                        let col = if b.percent <= self.store.s.low_battery {
                            t.red.to_qml()
                        } else {
                            t.hover.to_qml()
                        };
                        self.post_toast(ToastEvent {
                            key: "power".into(),
                            kind: "system".into(),
                            priority: PRI_CHARGING,
                            queueable: false,
                            duration_ms: 3000,
                            glyph: "\u{E83F}".into(),
                            accent: col,
                            title: "On battery".into(),
                            subtitle: format!("{}% left", b.percent),
                            body: String::new(),
                            app_name: String::new(),
                            value: 0.0,
                            value_text: String::new(),
                            interactive_slider: String::new(),
                            icon_url: String::new(),
                            count: 1,
                            started_at: now,
                            remain_ms: 3000,
                            click_action: ToastAction::None,
                        });
                    }
                }
            }
        } else {
            self.last_ac_online = Some(b.ac_online);
        }

        if !b.ac_online && self.store.s.ev_low_battery {
            if b.percent <= self.store.s.critical_battery && !self.crit_batt_warned {
                self.crit_batt_warned = true;
                self.post_toast(ToastEvent {
                    key: "battery".into(),
                    kind: "system".into(),
                    priority: PRI_URGENT,
                    queueable: true,
                    duration_ms: 0,
                    glyph: "\u{E850}".into(),
                    accent: t.red.to_qml(),
                    title: format!("Battery critical · {}%", b.percent),
                    subtitle: "Plug in your charger now".into(),
                    body: String::new(),
                    app_name: String::new(),
                    value: 0.0,
                    value_text: String::new(),
                    interactive_slider: String::new(),
                    icon_url: String::new(),
                    count: 1,
                    started_at: now,
                    remain_ms: 0,
                    click_action: ToastAction::None,
                });
            } else if b.percent <= self.store.s.low_battery && !self.low_batt_warned {
                self.low_batt_warned = true;
                let dur = self.store.s.system_ms.max(1500) as u64;
                self.post_toast(ToastEvent {
                    key: "battery".into(),
                    kind: "system".into(),
                    priority: PRI_SYSTEM,
                    queueable: true,
                    duration_ms: dur,
                    glyph: "\u{E851}".into(),
                    accent: t.orange.to_qml(),
                    title: format!("Battery low · {}%", b.percent),
                    subtitle: "Consider plugging in".into(),
                    body: String::new(),
                    app_name: String::new(),
                    value: 0.0,
                    value_text: String::new(),
                    interactive_slider: String::new(),
                    icon_url: String::new(),
                    count: 1,
                    started_at: now,
                    remain_ms: dur,
                    click_action: ToastAction::None,
                });
            }
        }

        if from_broadcast || prev.percent != b.percent || prev.ac_online != b.ac_online {
            self.push_island();
        }
    }

}
