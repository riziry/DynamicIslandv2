//! Island shell actions: hover, wheel, clicks, drops, Escape, OSD and the drop hint.

use super::*;
use crate::ai::{is_image_file, save_image_file};
use crate::features::toasts::PRI_URGENT;
use crate::services::notify::open_notification_app;

/// A dropped file's URL as a Windows path: file:///C:/My%20Files/a.png → C:\My Files\a.png
/// (file://server/share → \\server\share).
fn dropped_path(url: &str) -> String {
    let raw = if let Some(local) = url.strip_prefix("file:///") {
        local.to_string()
    } else if let Some(unc) = url.strip_prefix("file://") {
        format!("//{}", unc)
    } else {
        url.to_string()
    };
    let decoded = urlencoding::decode(&raw).map(|c| c.into_owned()).unwrap_or(raw);
    decoded.replace('/', "\\")
}

impl AppController {
    pub(super) fn act_island(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            "island:rect" => {
                let g = |k: &str, d: f64| payload.get(k).and_then(|v| v.as_f64()).unwrap_or(d);
                self.shell.interactive_rect = (g("x", 0.0), g("y", 0.0), g("w", 200.0), g("h", 40.0));
            }
            "island:hover" => self.shell.hovered = val_bool(&payload, false),
            "island:dragEnter" => {
                self.shell.drag_files = true;
                let ai_images = val_bool(&payload, false);
                let keep_open = self.shell.showing("shelf") || (self.shell.showing("ai") && ai_images);
                let keep_open = keep_open && self.shell.overlay.is_empty();
                if !keep_open {
                    if self.shell.is_open() {
                        self.collapse();
                    }
                    self.post_drop_hint();
                }
            }
            "island:dragLeave" => {
                self.shell.drag_files = false;
                self.clear_drop_hint();
            }
            "island:hoverOpen" => {
                if self.shell.drag_files || !self.store.s.hover_expand || self.shell.is_open() {
                    return;
                }
                let can_open = match self.toasts.active() {
                    None => !self.in_tab(),
                    Some(ev) => matches!(ev.kind.as_str(), "system" | "track" | "welcome"),
                };
                if can_open {
                    // a hover zone may name its page (the clock bubble opens Home)
                    let page = val_str(&payload);
                    self.expand(if page.is_empty() { None } else { Some(page.as_str()) }, false);
                }
            }
            // A click on something that stands for a page (the clock bubble → Home): open there, pinned
            "island:openPage" => {
                let page = val_str(&payload);
                if !page.is_empty() && !self.shell.is_open() {
                    self.expand(Some(page.as_str()), true);
                }
            }
            "island:leaveCollapse" => {
                if self.shell.expanded && !self.shell.pinned && self.shell.overlay.is_empty() {
                    self.collapse();
                }
            }
            "island:pin" => {
                if self.shell.expanded && !self.shell.pinned {
                    self.shell.pinned = true;
                    self.push_island();
                }
            }
            "island:click" => self.click_island(),
            "island:middleClick" => self.svc.play_pause(),
            "island:wheelVolume" => {
                let dir = val_i64(&payload, 0) as i32;
                if !self.store.s.scroll_volume || self.shell.is_open() || dir == 0 {
                    return;
                }
                if self.svc.audio.is_none() {
                    return;
                }
                self.svc.quiet_osd(now, 320);
                let Some(a) = &mut self.svc.audio else { return };
                a.step(dir);
                let (lv, mt) = (a.level, a.muted);
                if self.store.s.ev_volume {
                    self.show_volume_osd(lv, mt);
                }
            }
            "island:collapse" => self.collapse(),
            "island:escape" => self.escape(),
            "island:spaceKey" => {
                if self.shell.expanded {
                    if self.shell.page == "timer" && self.timer.running() {
                        self.toggle_timer_pause();
                    } else {
                        self.svc.play_pause();
                    }
                }
            }
            "island:dropFiles" => {
                self.shell.drag_files = false;
                self.clear_drop_hint();
                let paths: Vec<String> = payload
                    .get("paths")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|i| i.as_str())
                            .map(dropped_path)
                            .filter(|p| !p.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                if paths.is_empty() {
                    return;
                }
                if self.shell.showing("ai") && paths.iter().all(|p| is_image_file(p)) {
                    self.ai.attach(paths, save_image_file);
                    self.push_ai();
                    return;
                }
                self.add_shelf_paths(&paths);
                self.shell.shelf_on_next_open = true;
                self.expand(Some("shelf"), true);
            }
            "clipboard:suppressSelf" => self.clip.suppress(now, 1200),
            "event:dismiss" => self.dismiss_toast(),
            "osd:drag" => {
                let kind = payload.get("kind").and_then(|v| v.as_str()).unwrap_or("");
                let frac = payload.get("value").and_then(|v| v.as_f64()).unwrap_or(0.5).clamp(0.0, 1.0);
                self.svc.quiet_osd(now, 350);
                if kind == "volume" {
                    if let Some(a) = &mut self.svc.audio {
                        a.set_level(frac as f32);
                        let (lv, mt) = (a.level, a.muted);
                        self.show_volume_osd(lv, mt);
                    }
                } else if kind == "brightness" {
                    let pct = (frac * 100.0).round() as i32;
                    if let Some(b) = &self.svc.brightness {
                        b.set(pct);
                    }
                    self.show_brightness_osd(pct);
                }
            }
            _ => {}
        }
    }

    /// A click on the closed island: the toast's own action (open its page / app / settings, stop
    /// the alarm), else the mini tab reveals the pill, else the island opens.
    fn click_island(&mut self) {
        if self.shell.is_open() {
            return;
        }
        if let Some(ev) = self.toasts.active() {
            let urgent = ev.priority >= PRI_URGENT;
            match ev.click_action.clone() {
                ToastAction::OpenPage(p) => {
                    self.dismiss_toast();
                    self.expand(Some(p), true);
                    return;
                }
                ToastAction::OpenApp { aumid, app } => {
                    self.dismiss_toast();
                    open_notification_app(&aumid, &app, &self.launcher.apps().aumid_names, std::process::id());
                    return;
                }
                ToastAction::OpenSettings(sec) => {
                    self.dismiss_toast();
                    self.open_settings(Some(sec));
                    return;
                }
                ToastAction::StopAlarm => {
                    self.dismiss_toast();
                    return;
                }
                ToastAction::OpenConfig => {
                    self.dismiss_toast();
                    self.open_config_file();
                    return;
                }
                ToastAction::None if urgent => {
                    self.dismiss_toast();
                    return;
                }
                ToastAction::None => {}
            }
        }
        if self.in_tab() {
            self.presence.reveal();
            self.push_island();
        } else {
            self.expand(None, true);
        }
    }

    /// Escape: clears the launcher's query, backs out of a game, stops an AI reply, else closes.
    fn escape(&mut self) {
        if self.shell.overlay == "launcher" && self.launcher.has_query() {
            self.launcher.clear_query();
            self.push_launcher();
            self.push_island();
            return;
        }
        if self.shell.showing("games") && self.games.on_escape() {
            self.push_games();
            self.push_island();
            return;
        }
        if self.shell.showing("ai") && self.ai.cancel_if_busy() {
            self.push_ai();
            return;
        }
        self.collapse();
    }
}
