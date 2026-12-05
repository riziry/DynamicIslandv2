//! Toasts: the events the island shows (OSD, notifications, track changes, …), their priority and queue.

use super::*;

#[derive(Clone, Debug)]
pub enum ToastAction {
    None,
    OpenPage(&'static str),
    OpenApp { aumid: String, app: String },
    OpenSettings(&'static str),
    StopAlarm,
    /// Open the config file (its note says what is wrong in it).
    OpenConfig,
}

#[derive(Clone, Debug)]
pub struct ToastEvent {
    pub key: String,
    pub kind: String, // "system" | "osd" | "charging" | "track" | "notify" | "welcome" | "drop"
    pub priority: i32,
    pub queueable: bool,
    pub duration_ms: u64, // 0 = persistent until dismissed
    pub glyph: String,
    pub accent: String,
    pub title: String,
    pub subtitle: String,
    pub body: String,
    pub app_name: String,
    pub value: f64, // 0..1 for OSD/charging
    pub value_text: String,
    pub interactive_slider: String, // "" | "volume" | "brightness"
    pub icon_url: String,
    pub count: i32,
    pub started_at: Instant,
    pub remain_ms: u64,
    pub click_action: ToastAction,
}


impl AppController {
    pub fn post_toast(&mut self, mut ev: ToastEvent) {
        let now = Instant::now();
        ev.started_at = now;
        ev.remain_ms = ev.duration_ms;

        // Quiet fullscreen handling
        if self.fullscreen
            && self.store.s.fullscreen_quiet
            && !self.expanded
            && ev.priority <= PRI_TRACK
        {
            let col = if ev.kind == "track" {
                self.media.art_color.to_qml()
            } else {
                ev.accent.clone()
            };
            qt::emit_mini_ping(&col);
            return;
        }

        if self.expanded || !self.overlay.is_empty() {
            if ev.priority >= PRI_URGENT {
                self.collapse();
            } else if ev.queueable {
                self.enqueue_toast(ev);
                return;
            } else {
                return;
            }
        }

        if let Some(cur) = &mut self.active_toast {
            if !ev.key.is_empty() && cur.key == ev.key {
                let prev_count = cur.count;
                *cur = ev;
                if cur.kind == "notify" {
                    cur.count = prev_count + 1;
                }
                self.push_active_event();
                self.push_island();
                return;
            }
            if ev.priority >= cur.priority {
                let old = self.active_toast.take().unwrap();
                if old.queueable {
                    self.enqueue_toast(old);
                }
                self.active_toast = Some(ev);
                self.push_active_event();
                self.push_island();
                return;
            }
            if ev.queueable {
                self.enqueue_toast(ev);
            }
            return;
        }

        self.active_toast = Some(ev);
        self.push_active_event();
        self.push_island();
    }

    pub(crate) fn enqueue_toast(&mut self, mut ev: ToastEvent) {
        if let Some(existing) = self
            .toast_queue
            .iter_mut()
            .find(|q| !ev.key.is_empty() && q.key == ev.key)
        {
            let cnt = existing.count;
            *existing = ev;
            if existing.kind == "notify" {
                existing.count = cnt + 1;
            }
            return;
        }
        if self.toast_queue.len() >= 12 {
            self.toast_queue.remove(0);
        }
        ev.count = ev.count.max(1);
        self.toast_queue.push(ev);
    }

    pub fn dismiss_toast(&mut self) {
        if let Some(old) = self.active_toast.take() {
            if matches!(old.click_action, ToastAction::StopAlarm) {
                stop_alarm_sound();
            }
        }
        self.pop_next_queued_toast();
        self.push_active_event();
        self.push_island();
    }

    pub(crate) fn pop_next_queued_toast(&mut self) {
        if self.active_toast.is_some() || self.expanded || !self.overlay.is_empty() {
            return;
        }
        if self.toast_queue.is_empty() {
            return;
        }
        let mut best_idx = 0usize;
        for i in 1..self.toast_queue.len() {
            if self.toast_queue[i].priority > self.toast_queue[best_idx].priority {
                best_idx = i;
            }
        }
        let mut next = self.toast_queue.remove(best_idx);
        next.started_at = Instant::now();
        next.remain_ms = next.duration_ms;
        self.active_toast = Some(next);
    }

}
