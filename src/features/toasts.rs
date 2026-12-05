//! Toasts: the short events the island shows (OSD, notifications, track changes, …), which one is
//! on screen, the queue behind it, and when it runs out.
//!
//! Owns the event on screen and the queue. Callers say what the island is doing (open, quiet
//! fullscreen, hovered) and get back what should happen; publishing is theirs.

use serde_json::{json, Value};
use std::time::Instant;

pub const PRI_URGENT: i32 = 100;
pub const PRI_DROP: i32 = 99;
pub const PRI_OSD: i32 = 80;
pub const PRI_CHARGING: i32 = 75;
pub const PRI_SYSTEM: i32 = 70;
pub const PRI_NOTIFICATION: i32 = 60;
pub const PRI_TRACK: i32 = 40;

/// What a click on the toast does.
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

impl ToastEvent {
    /// A toast with nothing but its identity; the builder methods below fill in the rest.
    /// `key`: a newer toast with the same key replaces it in place.
    pub fn new(key: impl Into<String>, kind: &str, priority: i32, duration_ms: u64) -> Self {
        Self {
            key: key.into(),
            kind: kind.into(),
            priority,
            queueable: false,
            duration_ms,
            glyph: String::new(),
            accent: String::new(),
            title: String::new(),
            subtitle: String::new(),
            body: String::new(),
            app_name: String::new(),
            value: 0.0,
            value_text: String::new(),
            interactive_slider: String::new(),
            icon_url: String::new(),
            count: 1,
            started_at: Instant::now(),
            remain_ms: duration_ms,
            click_action: ToastAction::None,
        }
    }
    /// The common kind: an icon, a title and a line under it.
    pub fn system(key: impl Into<String>, priority: i32, duration_ms: u64) -> Self {
        Self::new(key, "system", priority, duration_ms)
    }
    /// Waits in the queue when something more important is on screen (instead of being dropped).
    pub fn queueable(mut self) -> Self {
        self.queueable = true;
        self
    }
    pub fn glyph(mut self, g: impl Into<String>) -> Self {
        self.glyph = g.into();
        self
    }
    pub fn accent(mut self, a: impl Into<String>) -> Self {
        self.accent = a.into();
        self
    }
    pub fn title(mut self, t: impl Into<String>) -> Self {
        self.title = t.into();
        self
    }
    pub fn subtitle(mut self, s: impl Into<String>) -> Self {
        self.subtitle = s.into();
        self
    }
    pub fn body(mut self, b: impl Into<String>) -> Self {
        self.body = b.into();
        self
    }
    pub fn app_name(mut self, a: impl Into<String>) -> Self {
        self.app_name = a.into();
        self
    }
    /// A level bar (0..1) and its label, for OSDs and charging.
    pub fn value(mut self, v: f64, text: impl Into<String>) -> Self {
        self.value = v;
        self.value_text = text.into();
        self
    }
    /// The level bar can be dragged: "volume" | "brightness".
    pub fn slider(mut self, kind: &str) -> Self {
        self.interactive_slider = kind.into();
        self
    }
    pub fn icon(mut self, url: impl Into<String>) -> Self {
        self.icon_url = url.into();
        self
    }
    pub fn on_click(mut self, a: ToastAction) -> Self {
        self.click_action = a;
        self
    }
}

/// Where a new toast goes, given what the island is doing.
#[derive(Debug, PartialEq, Eq)]
pub enum Route {
    /// Quiet fullscreen: no toast, just a ping of color on the mini tab.
    MiniPing,
    /// Urgent while the island is open: close it, then show the toast.
    CollapseFirst,
    /// The island is open: wait until it closes.
    Queue,
    /// The island is open and the toast isn't worth keeping.
    Drop,
    Show,
}

/// What a tick did to the toast on screen.
#[derive(Debug, PartialEq, Eq)]
pub enum ToastTick {
    /// Its time ran out: dismiss it.
    Expired,
    /// A notification is on screen (its countdown ring wants fresh numbers).
    Ticking,
    Quiet,
}

#[derive(Default)]
pub struct Toasts {
    active: Option<ToastEvent>,
    queue: Vec<ToastEvent>,
}

impl Toasts {
    pub fn new() -> Self {
        Self::default()
    }

    /// `quiet_fullscreen`: a fullscreen app is up and Settings says to keep quiet over it.
    pub fn route(ev: &ToastEvent, quiet_fullscreen: bool, expanded: bool, overlay_open: bool) -> Route {
        if quiet_fullscreen && !expanded && ev.priority <= PRI_TRACK {
            return Route::MiniPing;
        }
        if expanded || overlay_open {
            if ev.priority >= PRI_URGENT {
                return Route::CollapseFirst;
            }
            return if ev.queueable { Route::Queue } else { Route::Drop };
        }
        Route::Show
    }

    pub fn active(&self) -> Option<&ToastEvent> {
        self.active.as_ref()
    }

    pub fn is_showing(&self) -> bool {
        self.active.is_some()
    }

    pub fn active_priority(&self) -> Option<i32> {
        self.active.as_ref().map(|e| e.priority)
    }

    /// Whether the toast on screen is of this kind ("drop", "notify", …).
    pub fn showing_kind(&self, kind: &str) -> bool {
        self.active.as_ref().is_some_and(|e| e.kind == kind)
    }

    pub fn showing_key(&self, key: &str) -> bool {
        self.active.as_ref().is_some_and(|e| e.key == key)
    }

    /// The island opened over the toast: it's gone (the queue stays for later).
    pub fn clear(&mut self) {
        self.active = None;
    }

    /// Puts `ev` on screen, or behind the one there. True when what's on screen changed.
    /// The same key replaces the toast in place (a notification counts up); a higher or equal
    /// priority takes the screen (the one it pushed off waits, if it may); a lower one waits.
    pub fn show(&mut self, ev: ToastEvent) -> bool {
        let Some(cur) = &mut self.active else {
            self.active = Some(ev);
            return true;
        };
        if !ev.key.is_empty() && cur.key == ev.key {
            let prev_count = cur.count;
            *cur = ev;
            if cur.kind == "notify" {
                cur.count = prev_count + 1;
            }
            return true;
        }
        if ev.priority >= cur.priority {
            let old = self.active.replace(ev);
            if let Some(old) = old.filter(|o| o.queueable) {
                self.enqueue(old);
            }
            return true;
        }
        if ev.queueable {
            self.enqueue(ev);
        }
        false
    }

    /// Queues a toast for later; the same key replaces the queued one (a notification counts up).
    /// At most 12 wait: the oldest goes.
    pub fn enqueue(&mut self, mut ev: ToastEvent) {
        if let Some(existing) = self
            .queue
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
        if self.queue.len() >= 12 {
            self.queue.remove(0);
        }
        ev.count = ev.count.max(1);
        self.queue.push(ev);
    }

    /// Takes the toast off screen and lets the next queued one on (unless the island is open).
    /// Returns the one dismissed.
    pub fn dismiss(&mut self, island_open: bool) -> Option<ToastEvent> {
        let old = self.active.take();
        self.pop_next(island_open);
        old
    }

    /// The most important queued toast takes the empty screen (first queued wins a tie).
    pub fn pop_next(&mut self, island_open: bool) {
        if self.active.is_some() || island_open || self.queue.is_empty() {
            return;
        }
        let mut best_idx = 0usize;
        for i in 1..self.queue.len() {
            if self.queue[i].priority > self.queue[best_idx].priority {
                best_idx = i;
            }
        }
        let mut next = self.queue.remove(best_idx);
        next.started_at = Instant::now();
        next.remain_ms = next.duration_ms;
        self.active = Some(next);
    }

    /// Runs the clock of the toast on screen. `hover_paused`: the pointer is on the island and
    /// Settings says to hold toasts then (the time left stops, at no less than 0.9 s).
    pub fn tick(&mut self, now: Instant, hover_paused: bool) -> ToastTick {
        let Some(ev) = &mut self.active else {
            return ToastTick::Quiet;
        };
        if ev.duration_ms > 0 {
            let el = now.saturating_duration_since(ev.started_at).as_millis() as u64;
            if hover_paused {
                ev.remain_ms = ev.remain_ms.saturating_sub(el).max(900);
                ev.started_at = now;
            } else if el >= ev.remain_ms {
                return ToastTick::Expired;
            }
        }
        if ev.kind == "notify" {
            ToastTick::Ticking
        } else {
            ToastTick::Quiet
        }
    }

    /// The ActiveEvent slice.
    pub fn slice(&self, now: Instant, hover_paused: bool) -> Value {
        let Some(ev) = &self.active else {
            return json!({ "active": false });
        };
        let frac_left = if ev.duration_ms == 0 {
            1.0
        } else if hover_paused {
            (ev.remain_ms as f64 / ev.duration_ms as f64).clamp(0.0, 1.0)
        } else {
            let el = now.saturating_duration_since(ev.started_at).as_millis() as u64;
            let rem = ev.remain_ms.saturating_sub(el);
            (rem as f64 / ev.duration_ms as f64).clamp(0.0, 1.0)
        };
        json!({
            "active": true,
            "key": ev.key,
            "kind": ev.kind,
            "priority": ev.priority,
            "glyph": ev.glyph,
            "accent": ev.accent,
            "title": ev.title,
            "subtitle": ev.subtitle,
            "body": ev.body,
            "appName": ev.app_name,
            "value": ev.value,
            "valueText": ev.value_text,
            "interactiveSlider": ev.interactive_slider,
            "iconUrl": ev.icon_url,
            "count": ev.count,
            "durationMs": ev.duration_ms,
            "fracLeft": frac_left,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(key: &str, pri: i32, queueable: bool) -> ToastEvent {
        let mut e = ToastEvent::system(key, pri, 1000);
        e.queueable = queueable;
        e
    }

    #[test]
    fn higher_priority_takes_the_screen_and_the_other_waits() {
        let mut q = Toasts::new();
        assert!(q.show(t("a", PRI_SYSTEM, true)));
        assert!(q.show(t("b", PRI_URGENT, false)));
        assert!(q.showing_key("b"));
        // a lower one waits behind it
        assert!(!q.show(t("c", PRI_TRACK, true)));
        q.dismiss(false);
        // the queued system toast ("a") beats the track toast ("c")
        assert!(q.showing_key("a"));
        q.dismiss(false);
        assert!(q.showing_key("c"));
        q.dismiss(false);
        assert!(!q.is_showing());
    }

    #[test]
    fn same_key_replaces_in_place_and_notifications_count_up() {
        let mut q = Toasts::new();
        let mut n = ToastEvent::new("app:x", "notify", PRI_NOTIFICATION, 1000);
        n.title = "one".into();
        q.show(n.clone());
        n.title = "two".into();
        assert!(q.show(n));
        let a = q.active().unwrap();
        assert_eq!((a.title.as_str(), a.count), ("two", 2));
    }

    #[test]
    fn nothing_pops_while_the_island_is_open() {
        let mut q = Toasts::new();
        q.enqueue(t("a", PRI_SYSTEM, true));
        q.pop_next(true);
        assert!(!q.is_showing());
        q.pop_next(false);
        assert!(q.showing_key("a"));
    }

    #[test]
    fn routes() {
        let track = t("track", PRI_TRACK, false);
        let urgent = t("u", PRI_URGENT, true);
        let sys = t("s", PRI_SYSTEM, true);
        assert_eq!(Toasts::route(&track, true, false, false), Route::MiniPing);
        assert_eq!(Toasts::route(&sys, true, false, false), Route::Show);
        assert_eq!(Toasts::route(&urgent, false, true, false), Route::CollapseFirst);
        assert_eq!(Toasts::route(&sys, false, false, true), Route::Queue);
        assert_eq!(Toasts::route(&track, false, true, false), Route::Drop);
    }

    #[test]
    fn hover_holds_the_clock() {
        let mut q = Toasts::new();
        q.show(t("a", PRI_SYSTEM, false));
        let later = Instant::now() + std::time::Duration::from_millis(5000);
        assert_eq!(q.tick(later, true), ToastTick::Quiet);
        assert!(q.active().unwrap().remain_ms >= 900);
        let much_later = later + std::time::Duration::from_millis(1000);
        assert_eq!(q.tick(much_later, false), ToastTick::Expired);
    }
}
