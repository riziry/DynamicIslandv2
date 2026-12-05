//! App notifications from Windows' notification listener.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn on_notify_event(&mut self, ev: AppEvent) {
        let now = Instant::now();
        match ev {
            AppEvent::AppNotification {
                app,
                aumid,
                title,
                body,
                icon,
            } => {
                if !self.store.s.ev_apps {
                    return;
                }
                let app_low = app.to_ascii_lowercase();
                if self.store.s.notify_muted.iter().any(|m| {
                    let mt = m.trim().to_ascii_lowercase();
                    !mt.is_empty() && app_low.contains(&mt)
                }) {
                    return;
                }
                if self.store.s.do_not_disturb {
                    self.dnd_missed += 1;
                    return;
                }
                let mut icon_url = String::new();
                if let Some(img) = icon {
                    self.event_icon_rev = self.event_icon_rev.wrapping_add(1);
                    let k = format!("event_icon/{}", self.event_icon_rev);
                    qt::set_image(k.clone(), Arc::new(img));
                    icon_url = format!("image://di/{}", k);
                }
                let (shown_title, shown_body) = if self.store.s.notify_show_text {
                    (title, body)
                } else {
                    (app.clone(), "New notification".to_string())
                };
                let dur = self.store.s.app_notify_ms.max(1500) as u64;
                let key = format!(
                    "app:{}",
                    if aumid.is_empty() {
                        app.as_str()
                    } else {
                        aumid.as_str()
                    }
                );
                let acc = self.tokens().accent.to_qml();
                self.post_toast(ToastEvent {
                    key,
                    kind: "notify".into(),
                    priority: PRI_NOTIFICATION,
                    queueable: true,
                    duration_ms: dur,
                    glyph: "\u{EA8F}".into(),
                    accent: acc,
                    title: shown_title,
                    subtitle: String::new(),
                    body: shown_body,
                    app_name: app.clone(),
                    value: 0.0,
                    value_text: String::new(),
                    interactive_slider: String::new(),
                    icon_url,
                    count: 1,
                    started_at: now,
                    remain_ms: dur,
                    click_action: ToastAction::OpenApp { aumid, app },
                });
            }
            AppEvent::NotifyStatus(st) => {
                self.notify_status = st;
                self.push_settings();
            }
            _ => {}
        }
    }
}
