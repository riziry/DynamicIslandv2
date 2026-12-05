// Action dispatcher for QML (`Backend.dispatch(action, payload)`) and CLI `--ipc` commands.

use super::{
    fmt_minutes, play_chime_sound, AppController, FocusPhase, FocusSession, ToastAction, ToastEvent, ALL_PAGES, PRI_CHARGING, PRI_DROP, PRI_NOTIFICATION,
    PRI_OSD, PRI_SYSTEM, PRI_TRACK, PRI_URGENT,
};
use crate::ai::{is_image_file, save_image_file};
use crate::app_info::{data_dir, log_write};
use crate::dragdrop::{pick_folder_dialog, pick_images_dialog, start_shelf_drag_out};
use crate::installer;
use crate::launcher::{
    apply_wallpaper_async, download_online_wall, launch_app_entry, purity_bits, purity_from_choice,
    run_terminal_cmd, shell_open, LaunchAction,
};
use crate::qt;
use crate::services::notify::open_notification_app;
use crate::services::power_sys::set_caffeine_execution_state;
use crate::services::AppEvent;
use crate::store::{protect, set_startup, TodoItem, DEFAULT_HOTKEYS};
use rand::seq::SliceRandom;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

fn val_str(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        return s.to_string();
    }
    if let Some(s) = v.get("value").and_then(|x| x.as_str()) {
        return s.to_string();
    }
    if let Some(n) = v.get("value").and_then(|x| x.as_i64()) {
        return n.to_string();
    }
    if let Some(f) = v.get("value").and_then(|x| x.as_f64()) {
        return f.to_string();
    }
    String::new()
}

fn val_i64(v: &Value, default: i64) -> i64 {
    v.as_i64()
        .or_else(|| v.get("value").and_then(|x| x.as_i64()))
        .or_else(|| v.get("value").and_then(|x| x.as_f64()).map(|f| f as i64))
        .unwrap_or(default)
}

fn val_f64(v: &Value, default: f64) -> f64 {
    v.as_f64()
        .or_else(|| v.get("value").and_then(|x| x.as_f64()))
        .or_else(|| v.get("value").and_then(|x| x.as_i64()).map(|i| i as f64))
        .unwrap_or(default)
}

fn val_bool(v: &Value, default: bool) -> bool {
    v.as_bool()
        .or_else(|| v.get("value").and_then(|x| x.as_bool()))
        .unwrap_or(default)
}

impl AppController {
    pub fn dispatch_qml_action(&mut self, action: &str, payload: Value) {
        let now = Instant::now();
        match action {
            // ================================================================
            // Island Shell, Hover, Wheel, Click, Drop, Escape
            // ================================================================
            "island:rect" => {
                let x = payload.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let y = payload.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let w = payload.get("w").and_then(|v| v.as_f64()).unwrap_or(200.0);
                let h = payload.get("h").and_then(|v| v.as_f64()).unwrap_or(40.0);
                self.interactive_rect_logical = (x, y, w, h);
            }
            "island:hover" => {
                self.hovered = val_bool(&payload, false);
            }
            "island:dragEnter" => {
                self.drag_files_active = true;
                let ai_images = val_bool(&payload, false);
                let keep_open = self.expanded
                    && self.overlay.is_empty()
                    && (self.current_page == "shelf" || (self.current_page == "ai" && ai_images));
                if !keep_open {
                    if self.expanded || !self.overlay.is_empty() {
                        self.collapse();
                    }
                    self.post_drop_hint();
                }
            }
            "island:dragLeave" => {
                self.drag_files_active = false;
                self.clear_drop_hint();
            }
            "island:hoverOpen" => {
                if self.drag_files_active {
                    return;
                }
                if self.store.s.hover_expand && !self.expanded && self.overlay.is_empty() {
                    let can_open = match &self.active_toast {
                        None => !self.want_mini() || self.mini_reveal,
                        Some(ev) => matches!(ev.kind.as_str(), "system" | "track" | "welcome"),
                    };
                    if can_open {
                        // a hover zone may name its page (the clock bubble opens Home)
                        let page = val_str(&payload);
                        self.expand(if page.is_empty() { None } else { Some(page.as_str()) }, false);
                    }
                }
            }
            // A click on something that stands for a page (the clock bubble → Home): open there, pinned
            "island:openPage" => {
                let page = val_str(&payload);
                if !page.is_empty() && !self.expanded && self.overlay.is_empty() {
                    self.expand(Some(page.as_str()), true);
                }
            }
            "island:leaveCollapse" => {
                if self.expanded && !self.pinned && self.overlay.is_empty() {
                    self.collapse();
                }
            }
            "island:pin" => {
                if self.expanded && !self.pinned {
                    self.pinned = true;
                    self.push_island();
                }
            }
            "island:click" => {
                if self.expanded || !self.overlay.is_empty() {
                    return;
                }
                if let Some(ev) = self.active_toast.clone() {
                    let act = ev.click_action.clone();
                    let urgent = ev.priority >= PRI_URGENT;
                    match act {
                        ToastAction::OpenPage(p) => {
                            self.dismiss_toast();
                            self.expand(Some(p), true);
                            return;
                        }
                        ToastAction::OpenApp { aumid, app } => {
                            self.dismiss_toast();
                            open_notification_app(
                                &aumid,
                                &app,
                                &self.apps.aumid_names,
                                std::process::id(),
                            );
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
                        ToastAction::None => {
                            if urgent {
                                self.dismiss_toast();
                                return;
                            }
                        }
                    }
                }
                if self.want_mini() && !self.mini_reveal {
                    self.mini_reveal = true;
                    self.push_island();
                } else {
                    self.expand(None, true);
                }
            }
            "island:middleClick" => {
                if let Some(ms) = &self.media_svc {
                    ms.play_pause();
                }
            }
            "island:wheelVolume" => {
                if self.store.s.scroll_volume && !self.expanded && self.overlay.is_empty() {
                    let dir = val_i64(&payload, 0) as i32;
                    if dir != 0 {
                        if let Some(a) = &mut self.audio {
                            self.suppress_osd_until = now + Duration::from_millis(320);
                            a.step(dir);
                            let lv = a.level;
                            let mt = a.muted;
                            if self.store.s.ev_volume {
                                self.show_volume_osd(lv, mt);
                            }
                        }
                    }
                }
            }
            "island:collapse" => {
                self.collapse();
            }
            "island:escape" => {
                if self.overlay == "launcher" && !self.launcher_query.is_empty() {
                    self.launcher_query.clear();
                    self.launcher_sel = 0;
                    self.push_launcher();
                    self.push_island();
                    return;
                }
                if self.expanded && self.current_page == "games" && self.games.on_escape() {
                    self.push_games();
                    self.push_island();
                    return;
                }
                if self.expanded && self.current_page == "ai" {
                    if let Some(ai) = &mut self.ai {
                        if ai.busy {
                            ai.cancel();
                            self.ai_thinking = false;
                            self.ai_stream_buf.clear();
                            self.push_ai();
                            return;
                        }
                    }
                }
                self.collapse();
            }
            "island:spaceKey" => {
                if self.expanded {
                    if self.current_page == "timer" && self.timer.running {
                        self.toggle_timer_pause();
                    } else if let Some(ms) = &self.media_svc {
                        ms.play_pause();
                    }
                }
            }
            "island:dropFiles" => {
                self.drag_files_active = false;
                self.clear_drop_hint();
                let mut paths: Vec<String> = Vec::new();
                if let Some(arr) = payload.get("paths").and_then(|v| v.as_array()) {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            // file:///C:/My%20Files/a.png → C:\My Files\a.png (file://server/share → \\server\share)
                            let raw = if let Some(local) = s.strip_prefix("file:///") {
                                local.to_string()
                            } else if let Some(unc) = s.strip_prefix("file://") {
                                format!("//{}", unc)
                            } else {
                                s.to_string()
                            };
                            let decoded = urlencoding::decode(&raw)
                                .map(|c| c.into_owned())
                                .unwrap_or(raw);
                            let clean = decoded.replace('/', "\\");
                            if !clean.is_empty() {
                                paths.push(clean);
                            }
                        }
                    }
                }
                if paths.is_empty() {
                    return;
                }
                if self.expanded
                    && self.current_page == "ai"
                    && paths.iter().all(|p| is_image_file(p))
                {
                    for p in paths {
                        if self.ai_pending_images.len() >= 6 {
                            break;
                        }
                        if let Some(saved) = save_image_file(&p) {
                            self.ai_pending_images.push(saved);
                        }
                    }
                    self.push_ai();
                    return;
                }
                self.add_shelf_paths(&paths);
                self.shelf_on_next_open = true;
                self.expand(Some("shelf"), true);
            }
            "clipboard:suppressSelf" => {
                self.suppress_clip_until = now + Duration::from_millis(1200);
            }
            "event:dismiss" => {
                self.dismiss_toast();
            }
            // Media page volume row (no OSD: the slider itself is the feedback)
            "media:setVolume" => {
                let frac = val_f64(&payload, 0.5).clamp(0.0, 1.0);
                self.suppress_osd_until = now + Duration::from_millis(400);
                if let Some(a) = &mut self.audio {
                    a.set_level(frac as f32);
                }
                self.push_media();
            }
            "media:toggleMute" => {
                self.suppress_osd_until = now + Duration::from_millis(400);
                if let Some(a) = &mut self.audio {
                    a.toggle_mute();
                }
                self.push_media();
            }
            "osd:drag" => {
                let kind = payload.get("kind").and_then(|v| v.as_str()).unwrap_or("");
                let frac = payload
                    .get("value")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.5)
                    .clamp(0.0, 1.0);
                self.suppress_osd_until = now + Duration::from_millis(350);
                if kind == "volume" {
                    if let Some(a) = &mut self.audio {
                        a.set_level(frac as f32);
                        let lv = a.level;
                        let mt = a.muted;
                        self.show_volume_osd(lv, mt);
                    }
                } else if kind == "brightness" {
                    let pct = (frac * 100.0).round() as i32;
                    if let Some(b) = &self.brightness {
                        b.set(pct);
                    }
                    self.show_brightness_osd(pct);
                }
            }

            // ================================================================
            // Page Carousel & Home Shortcuts & Tray
            // ================================================================
            "page:go" => {
                let target = val_str(&payload);
                if ALL_PAGES.contains(&target.as_str()) {
                    self.expand(Some(&target), true);
                }
            }
            "page:index" => {
                let idx = val_i64(&payload, -1) as usize;
                let pages = self.ordered_pages(false);
                if let Some(k) = pages.get(idx).cloned() {
                    self.expand(Some(&k), true);
                }
            }
            "page:step" => {
                let mut delta = val_i64(&payload, 0) as isize;
                let from_swipe = payload
                    .get("swipe")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if from_swipe && self.store.s.invert_swipe {
                    delta = -delta;
                }
                if !self.expanded {
                    self.expand(None, false);
                    return;
                }
                let pages = self.ordered_pages(false);
                if pages.len() <= 1 || delta == 0 {
                    return;
                }
                let cur_idx = pages
                    .iter()
                    .position(|p| p == &self.current_page)
                    .unwrap_or(0) as isize;
                let n = pages.len() as isize;
                let next_idx = if self.store.s.loop_pages {
                    ((cur_idx + delta) % n + n) % n
                } else {
                    (cur_idx + delta).clamp(0, n - 1)
                } as usize;
                if next_idx != cur_idx as usize {
                    let target = pages[next_idx].clone();
                    if self.transient_page.as_deref() != Some(target.as_str()) {
                        self.transient_page = None;
                    }
                    self.expand(Some(&target), true);
                }
            }
            "home:tile" => {
                let id = val_str(&payload);
                match id.as_str() {
                    "search" => self.open_overlay("launcher"),
                    "walls" => self.open_overlay("wallpaper"),
                    "caffeine" => self.set_caffeine(!self.caffeine),
                    "settings" => {
                        self.collapse();
                        self.open_settings(None);
                    }
                    other if ALL_PAGES.contains(&other) => self.expand(Some(other), true),
                    _ => {}
                }
            }
            "tray:open" => {
                if self.expanded {
                    self.collapse();
                } else {
                    self.expand(None, true);
                }
            }
            "tray:launcher" => self.open_overlay("launcher"),
            "tray:wallpapers" => self.open_overlay("wallpaper"),
            "tray:settings" => self.open_settings(None),
            "tray:wizard" => self.open_wizard(0),
            "tray:dnd" => {
                let on = val_bool(&payload, !self.store.s.do_not_disturb);
                self.set_do_not_disturb(on);
            }
            "tray:caffeine" => {
                let on = val_bool(&payload, !self.caffeine);
                self.set_caffeine(on);
            }
            "tray:quit" => {
                self.store.save_settings();
                self.store.save_todos();
                qt::quit_app();
            }

            // ================================================================
            // Media Controls
            // ================================================================
            "media:playPause" => {
                if let Some(ms) = &self.media_svc {
                    ms.play_pause();
                }
            }
            "media:prev" => {
                if let Some(ms) = &self.media_svc {
                    ms.prev();
                }
            }
            "media:next" => {
                if let Some(ms) = &self.media_svc {
                    ms.next();
                }
            }
            // Lyrics view: this song's words a little later (+) or earlier (−), or back on time
            "lyrics:nudge" => {
                let delta = val_f64(&payload, 0.0).clamp(-5.0, 5.0);
                self.nudge_lyrics(delta, false);
            }
            "lyrics:nudgeReset" => {
                self.nudge_lyrics(0.0, true);
            }
            "media:seek" => {
                let frac = val_f64(&payload, 0.0).clamp(0.0, 1.0);
                if self.media.duration_secs > 0.5 {
                    self.media.position_secs = frac * self.media.duration_secs;
                    self.media.timeline_at = now;
                    if let Some(ms) = &self.media_svc {
                        ms.seek(frac);
                    }
                    self.push_media();
                }
            }
            "media:nextSession" => {
                if let Some(ms) = &self.media_svc {
                    ms.cycle_session();
                }
            }

            // ================================================================
            // Timer
            // ================================================================
            "timer:adjust" => {
                let d = val_i64(&payload, 0) as i32;
                let step = if self.timer.setup_mins >= 60 {
                    d * 5
                } else {
                    d
                };
                self.timer.setup_mins = (self.timer.setup_mins + step).clamp(1, 600);
                self.store.s.timer_last_minutes = self.timer.setup_mins;
                self.store.save_settings();
                self.push_timer();
            }
            "timer:preset" => {
                let mins = val_i64(&payload, 5).clamp(1, 600) as i32;
                self.timer.setup_mins = mins;
                self.store.s.timer_last_minutes = mins;
                self.store.save_settings();
                self.start_timer_secs((mins as f64) * 60.0);
            }
            "timer:start" => {
                let secs = (self.timer.setup_mins as f64) * 60.0;
                self.start_timer_secs(secs);
            }
            "timer:pauseToggle" => {
                self.toggle_timer_pause();
            }
            "timer:addMin" => {
                if self.timer.running {
                    self.timer.rem_secs += 60.0;
                    self.timer.total_secs += 60.0;
                    self.push_timer();
                    self.push_island();
                }
            }
            "timer:mode" => {
                // payload "focus" | "timer": which setup the Timer page shows
                self.store.s.timer_focus_mode = val_str(&payload) == "focus";
                self.store.save_settings();
                self.push_timer();
            }
            "timer:focusAdjust" => {
                // { field: "focus" | "break" | "long" | "rounds", delta }
                let field = payload.get("field").and_then(|v| v.as_str()).unwrap_or("");
                let d = payload.get("delta").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let s = &mut self.store.s;
                match field {
                    "focus" => {
                        // 5-minute steps past 30 min, minutes below it
                        let step = if s.focus_mins + d.min(0) >= 30 { d * 5 } else { d };
                        s.focus_mins = (s.focus_mins + step).clamp(1, 180);
                    }
                    "break" => s.break_mins = (s.break_mins + d).clamp(1, 60),
                    "long" => {
                        let step = if s.long_break_mins + d.min(0) >= 10 { d * 5 } else { d };
                        s.long_break_mins = (s.long_break_mins + step).clamp(0, 90);
                    }
                    "rounds" => s.focus_rounds = (s.focus_rounds + d).clamp(1, 12),
                    _ => return,
                }
                self.store.save_settings();
                self.push_timer();
            }
            "timer:focusStart" => {
                self.start_focus_session();
            }
            "timer:skip" => {
                if self.timer.running && self.timer.focus.is_some() {
                    self.advance_focus(true);
                }
            }
            "timer:cancel" => {
                self.timer.focus = None;
                self.timer.running = false;
                self.timer.paused = false;
                self.timer.rem_secs = 0.0;
                self.push_timer();
                self.push_island();
            }

            // ================================================================
            // To-dos
            // ================================================================
            "todo:add" => {
                let txt = val_str(&payload).trim().to_string();
                if txt.is_empty() {
                    return;
                }
                if self.store.todos.len() >= self.store.s.todo_max.max(1) as usize {
                    return;
                }
                let first_done = self
                    .store
                    .todos
                    .iter()
                    .position(|t| t.done)
                    .unwrap_or(self.store.todos.len());
                self.store.todos.insert(first_done, TodoItem::new(txt));
                self.store.save_todos();
                self.push_todos();
                self.push_island();
            }
            "todo:toggle" => {
                let idx = val_i64(&payload, -1) as usize;
                if let Some(it) = self.store.todos.get_mut(idx) {
                    it.done = !it.done;
                    // Sort open items above completed items while preserving relative order
                    self.store.todos.sort_by_key(|t| t.done);
                    self.store.save_todos();
                    self.push_todos();
                    self.push_island();
                }
            }
            "todo:edit" => {
                let idx = payload
                    .get("idx")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(usize::MAX as u64) as usize;
                let txt = payload
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if idx < self.store.todos.len() {
                    if txt.is_empty() {
                        self.store.todos.remove(idx);
                    } else {
                        self.store.todos[idx].text = txt;
                    }
                    self.store.save_todos();
                    self.push_todos();
                    self.push_island();
                }
            }
            "todo:delete" => {
                let idx = val_i64(&payload, -1) as usize;
                if idx < self.store.todos.len() {
                    self.store.todos.remove(idx);
                    self.store.save_todos();
                    self.push_todos();
                    self.push_island();
                }
            }
            "todo:clearDone" => {
                self.store.todos.retain(|t| !t.done);
                self.store.save_todos();
                self.push_todos();
                self.push_island();
            }
            // Pop the list out into its own always-on-top window (true), or close it (false).
            // No payload toggles.
            "todo:float" => {
                let on = match payload.get("value") {
                    Some(Value::Bool(b)) => *b,
                    _ => !self.store.s.todo_float,
                };
                if on != self.store.s.todo_float {
                    self.store.s.todo_float = on;
                    // popping it out always opens the list itself, never a leftover edge tab
                    self.store.s.todo_tucked = false;
                    self.store.save_settings();
                    // windows first: the window reads this flag as it is created by the settings push
                    self.todo_float_from_island = on;
                    self.push_windows();
                    self.push_settings();
                }
                if on && self.current_page == "todo" {
                    // the list just moved out: the island closes on it (and drops the page until
                    // the window closes; the next open picks its page afresh, never To-do)
                    self.collapse();
                }
                // page list changed (To-do left or came back)
                self.push_island();
            }
            // The window was moved / resized (sent once the drag ends): remember it, no re-push
            // (the window already sits there) and a debounced write.
            "todo:floatGeom" => {
                let g = |k: &str, d: i32| {
                    payload
                        .get(k)
                        .and_then(|v| v.as_f64())
                        .map(|f| f.round() as i32)
                        .unwrap_or(d)
                };
                let s = &mut self.store.s;
                s.todo_float_x = g("x", s.todo_float_x);
                s.todo_float_y = g("y", s.todo_float_y);
                s.todo_float_w = g("w", s.todo_float_w).clamp(240, 900);
                s.todo_float_h = g("h", s.todo_float_h).clamp(200, 1200);
                self.settings_save_due = Some(now + Duration::from_millis(400));
            }
            // Tucked into an edge tab (or the tab was slid along the edge): {edge, x, y}.
            // The window already shows it; just remember it (debounced write, no re-push).
            "todo:tuck" => {
                let g = |k: &str, d: i32| {
                    payload
                        .get(k)
                        .and_then(|v| v.as_f64())
                        .map(|f| f.round() as i32)
                        .unwrap_or(d)
                };
                let s = &mut self.store.s;
                s.todo_tucked = true;
                s.todo_tuck_edge = g("edge", s.todo_tuck_edge).clamp(0, 1);
                s.todo_tuck_x = g("x", s.todo_tuck_x);
                s.todo_tuck_y = g("y", s.todo_tuck_y);
                self.settings_save_due = Some(now + Duration::from_millis(400));
            }
            "todo:untuck" => {
                self.store.s.todo_tucked = false;
                self.settings_save_due = Some(now + Duration::from_millis(400));
            }

            // ================================================================
            // Shelf
            // ================================================================
            "shelf:setMode" => {
                let m = val_str(&payload);
                self.store.s.shelf_drag_mode = if m == "move" {
                    "move".into()
                } else {
                    "copy".into()
                };
                self.store.save_settings();
                self.push_shelf();
                self.push_settings();
            }
            "shelf:toggleKeep" => {
                self.store.s.shelf_keep_after_drag = !self.store.s.shelf_keep_after_drag;
                self.store.save_settings();
                self.push_shelf();
                self.push_settings();
            }
            "shelf:copyPaths" => {
                let joined = self.store.s.shelf_items.join("\r\n");
                if !joined.is_empty() {
                    self.suppress_clip_until = now + Duration::from_millis(1200);
                    copy_utf16_clipboard(&joined);
                }
            }
            "shelf:clear" => {
                self.store.s.shelf_items.clear();
                self.store.save_settings();
                self.push_shelf();
                self.push_island();
            }
            "shelf:remove" => {
                let idx = val_i64(&payload, -1) as usize;
                if idx < self.store.s.shelf_items.len() {
                    self.store.s.shelf_items.remove(idx);
                    self.store.save_settings();
                    self.push_shelf();
                    self.push_island();
                }
            }
            "shelf:open" => {
                let idx = val_i64(&payload, -1) as usize;
                if let Some(p) = self.store.s.shelf_items.get(idx) {
                    shell_open(p);
                }
            }
            "shelf:reveal" => {
                let idx = val_i64(&payload, -1) as usize;
                if let Some(p) = self.store.s.shelf_items.get(idx) {
                    let _ = Command::new("explorer.exe")
                        .arg(format!("/select,{}", p))
                        .spawn();
                }
            }
            "shelf:dragOut" => {
                let idx = val_i64(&payload, -1);
                let files: Vec<String> = if idx < 0 {
                    self.store.s.shelf_items.clone()
                } else if let Some(p) = self.store.s.shelf_items.get(idx as usize) {
                    vec![p.clone()]
                } else {
                    Vec::new()
                };
                if files.is_empty() {
                    return;
                }
                let move_mode = self.store.s.shelf_drag_mode == "move";
                let dropped = start_shelf_drag_out(&files, move_mode);
                if dropped && !self.store.s.shelf_keep_after_drag {
                    self.store.s.shelf_items.retain(|x| !files.contains(x));
                    self.store.save_settings();
                    self.push_shelf();
                    self.push_island();
                }
            }

            // ================================================================
            // AI Chat
            // ================================================================
            "ai:setProvider" => {
                let p = val_str(&payload);
                if ["claude", "gemini", "gpt"].contains(&p.as_str()) {
                    self.store.s.ai_provider = p.clone();
                    self.store.save_settings();
                    self.ai_error.clear();
                    if let Some(ai) = &self.ai {
                        ai.fetch_models(&p, &self.store.s);
                    }
                    self.push_ai();
                    self.push_settings();
                }
            }
            "ai:cycleMethod" => {
                self.store.s.ai_method = match self.store.s.ai_method.as_str() {
                    "auto" => "cli".into(),
                    "cli" => "key".into(),
                    _ => "auto".into(),
                };
                self.store.save_settings();
                let p = self.store.s.ai_provider.clone();
                if let Some(ai) = &self.ai {
                    ai.fetch_models(&p, &self.store.s);
                }
                self.push_ai();
                self.push_settings();
            }
            "ai:setMethod" => {
                let m = val_str(&payload);
                if ["auto", "cli", "key"].contains(&m.as_str()) {
                    self.store.s.ai_method = m;
                    self.store.save_settings();
                    let p = self.store.s.ai_provider.clone();
                    if let Some(ai) = &self.ai {
                        ai.fetch_models(&p, &self.store.s);
                    }
                    self.push_ai();
                    self.push_settings();
                }
            }
            "ai:setModel" => {
                let m = val_str(&payload).trim().to_string();
                let p = self.store.s.ai_provider.clone();
                if m.is_empty() {
                    self.store.s.ai_models.remove(&p);
                } else {
                    self.store.s.ai_models.insert(p, m);
                }
                self.store.save_settings();
                self.push_ai();
            }
            "ai:fetchModels" => {
                let p = self.store.s.ai_provider.clone();
                if let Some(ai) = &self.ai {
                    ai.fetch_models(&p, &self.store.s);
                }
            }
            "ai:fetchUsage" => {
                let p = self.store.s.ai_provider.clone();
                if let Some(ai) = &self.ai {
                    ai.fetch_usage(&p, &self.store.s);
                }
            }
            "ai:toggleBig" => {
                self.ai_big = !self.ai_big;
                self.push_island();
            }
            "ai:newChat" => {
                self.ai_thinking = false;
                self.ai_stream_buf.clear();
                self.ai_error.clear();
                self.ai_pending_images.clear();
                if let Some(ai) = &mut self.ai {
                    ai.new_chat();
                }
                self.push_ai();
            }
            "ai:send" => {
                let text = val_str(&payload).trim().to_string();
                if text.is_empty() && self.ai_pending_images.is_empty() {
                    return;
                }
                self.ai_error.clear();
                self.ai_stream_buf.clear();
                self.ai_thinking = true;
                let imgs = std::mem::take(&mut self.ai_pending_images);
                if let Some(ai) = &mut self.ai {
                    ai.send(text, imgs, &self.store.s);
                }
                self.push_ai();
            }
            "ai:cancel" => {
                if let Some(ai) = &mut self.ai {
                    ai.cancel();
                }
                self.ai_thinking = false;
                self.ai_stream_buf.clear();
                self.push_ai();
            }
            "ai:signIn" => {
                let mut p = val_str(&payload);
                if p.is_empty() {
                    p = self.store.s.ai_provider.clone();
                }
                if self.store.s.ai_method == "key" {
                    self.open_settings(Some("ai"));
                } else if let Some(ai) = &self.ai {
                    ai.sign_in(&p, &self.store.s);
                }
            }
            "ai:updateCli" => {
                let p = val_str(&payload);
                if let Some(ai) = &self.ai {
                    ai.update_cli(&p, &self.store.s);
                }
            }
            "ai:setApiKey" => {
                let prov = payload
                    .get("provider")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let key = payload
                    .get("key")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if ["claude", "gemini", "gpt"].contains(&prov.as_str()) {
                    if key.is_empty() {
                        self.store.s.ai_keys.remove(&prov);
                    } else {
                        self.store.s.ai_keys.insert(prov.clone(), protect(&key));
                    }
                    self.store.save_settings();
                    if let Some(ai) = &self.ai {
                        ai.refresh_status(&self.store.s);
                    }
                    self.push_ai();
                    self.push_settings();
                }
            }
            "ai:pickImages" => {
                let files = pick_images_dialog(self.island_hwnd);
                for f in files {
                    if self.ai_pending_images.len() >= 6 {
                        break;
                    }
                    if let Some(saved) = save_image_file(&f) {
                        self.ai_pending_images.push(saved);
                    }
                }
                self.push_ai();
            }
            "ai:removeImage" => {
                let idx = val_i64(&payload, -1) as usize;
                if idx < self.ai_pending_images.len() {
                    self.ai_pending_images.remove(idx);
                    self.push_ai();
                }
            }
            "ai:checkStatus" => {
                if self.ai_status_checking {
                    return;
                }
                if let Some(ai) = &self.ai {
                    // the probes run each CLI and can take a few seconds: show that it's working
                    self.ai_status_checking = true;
                    self.push_ai();
                    ai.refresh_status(&self.store.s);
                }
            }
            "ai:openUrl" => {
                let u = val_str(&payload);
                if !u.is_empty() {
                    shell_open(&u);
                }
            }

            // ================================================================
            // Games
            // ================================================================
            "game:action" => {
                let id = payload
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| val_str(&payload));
                let right = payload
                    .get("right")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let prev_best = self.store.s.game_best.clone();
                if self
                    .games
                    .on_action(&id, right, now, &self.sink, &mut self.store.s)
                {
                    if self.store.s.game_best != prev_best {
                        self.store.save_settings();
                    }
                    self.push_games();
                    self.push_island();
                }
            }
            "game:key" => {
                let vk = qt_key_to_vk(val_i64(&payload, 0) as i32);
                if vk != 0 {
                    let prev_best = self.store.s.game_best.clone();
                    if self
                        .games
                        .on_key(vk, now, &self.sink, &mut self.store.s)
                    {
                        if self.store.s.game_best != prev_best {
                            self.store.save_settings();
                        }
                        self.push_games();
                    }
                }
            }

            // ================================================================
            // Launcher
            // ================================================================
            "launcher:query" => {
                self.launcher_query = val_str(&payload);
                self.launcher_sel = 0;
                self.push_launcher();
                self.push_island();
            }
            "launcher:moveSel" => {
                let delta = val_i64(&payload, 0) as isize;
                let n = self.launcher_results.len() as isize;
                if n > 0 {
                    self.launcher_sel =
                        (((self.launcher_sel as isize + delta) % n + n) % n) as usize;
                    self.push_launcher();
                }
            }
            "launcher:setSel" => {
                let idx = val_i64(&payload, 0) as usize;
                if idx < self.launcher_results.len() && idx != self.launcher_sel {
                    self.launcher_sel = idx;
                    self.push_launcher();
                }
            }
            "launcher:exec" => {
                let idx = if payload.is_null() || payload == Value::Object(Default::default()) {
                    self.launcher_sel
                } else {
                    val_i64(&payload, self.launcher_sel as i64) as usize
                };
                if let Some(res) = self.launcher_results.get(idx).cloned() {
                    self.execute_launch_action(res.action);
                }
            }
            // Clipboard history (launcher): paste an entry, forget one, forget all
            // Clipboard history (Shelf page). Entries are addressed by id: indices shift with
            // every copy.
            "clip:copy" => {
                let id = val_i64(&payload, -1) as u64;
                self.copy_clip(id);
            }
            // a password's eye: show / hide it (all hidden again when the island closes)
            "clip:reveal" => {
                let id = val_i64(&payload, -1) as u64;
                if self.clips.toggle_reveal(id) {
                    self.publish_shelf();
                }
            }
            "clip:remove" => {
                let id = val_i64(&payload, -1) as u64;
                if self.clips.remove_id(id) {
                    self.publish_shelf();
                }
            }
            "clip:clear" => {
                self.clips.clear();
                self.publish_shelf();
            }
            // keep it: a .txt file on the Shelf (saved in the data folder). Never a password.
            "clip:toShelf" => {
                let id = val_i64(&payload, -1) as u64;
                let max = self.store.s.shelf_max.max(1) as usize;
                if self.store.s.shelf_items.len() >= max {
                    return;
                }
                let dir = data_dir().join("Shelf clips");
                if let Some(path) = self.clips.by_id(id).and_then(|e| clip_to_file(e, &dir)) {
                    if !self.store.s.shelf_items.contains(&path) {
                        self.store.s.shelf_items.push(path);
                        self.store.save_settings();
                    }
                    self.push_shelf();
                    self.push_island();
                }
            }
            // drag a clip out as a .txt file into any app or folder. Never a password.
            "clip:dragOut" => {
                let id = val_i64(&payload, -1) as u64;
                let dir = std::env::temp_dir().join("DynamicIsland clips");
                if let Some(path) = self.clips.by_id(id).and_then(|e| clip_to_file(e, &dir)) {
                    start_shelf_drag_out(&[path], false);
                }
            }
            "launcher:openApp" => {
                let path = val_str(&payload);
                if !path.is_empty() {
                    launch_app_entry(&path, &mut self.store.s);
                    self.store.save_settings();
                    self.collapse();
                }
            }

            // ================================================================
            // Wallpapers
            // ================================================================
            "wall:setTab" => {
                let tab = val_str(&payload);
                self.wall.tab = if tab == "online" {
                    "online".into()
                } else {
                    "local".into()
                };
                let prov_mismatch = self
                    .wall
                    .online_items
                    .first()
                    .map(|w| w.provider.as_str() != self.store.s.online_provider.as_str())
                    .unwrap_or(false);
                if self.wall.tab == "online" && (self.wall.online_items.is_empty() || prov_mismatch)
                {
                    self.load_online_wallpapers(true);
                } else if self.wall.tab == "local" && self.wall.local_files.is_empty() {
                    self.refresh_local_wallpapers();
                }
                self.push_wallpapers();
            }
            "wall:cycleFit" => {
                self.store.s.wallpaper_fit = (self.store.s.wallpaper_fit + 1) % 4;
                self.store.save_settings();
                if !self.wall.current_path.is_empty() && Path::new(&self.wall.current_path).is_file()
                {
                    apply_wallpaper_async(
                        self.wall.current_path.clone(),
                        self.store.s.wallpaper_fit,
                        false,
                        self.sink.clone(),
                    );
                }
                self.push_wallpapers();
                self.push_settings();
            }
            "wall:shuffleLocal" => {
                let candidates: Vec<String> = self
                    .wall
                    .local_files
                    .iter()
                    .filter(|p| !p.eq_ignore_ascii_case(&self.wall.current_path))
                    .cloned()
                    .collect();
                if let Some(pick) = candidates.choose(&mut rand::thread_rng()).cloned() {
                    apply_wallpaper_async(
                        pick,
                        self.store.s.wallpaper_fit,
                        true,
                        self.sink.clone(),
                    );
                }
            }
            "wall:openFolder" => {
                let dir = &self.store.s.wallpaper_dir;
                let _ = std::fs::create_dir_all(dir);
                shell_open(dir);
            }
            "wall:browseFolder" => {
                let owner = self
                    .aux_hwnds
                    .get("settings")
                    .copied()
                    .unwrap_or(self.island_hwnd);
                if let Some(chosen) = pick_folder_dialog(owner, &self.store.s.wallpaper_dir) {
                    self.store.s.wallpaper_dir = chosen;
                    self.store.save_settings();
                    self.refresh_local_wallpapers();
                    self.push_wallpapers();
                    self.push_settings();
                }
            }
            "wall:applyLocal" => {
                let path = payload
                    .get("path")
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| val_str(&payload));
                let close = payload
                    .get("close")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if !path.is_empty() {
                    apply_wallpaper_async(
                        path,
                        self.store.s.wallpaper_fit,
                        close,
                        self.sink.clone(),
                    );
                    if close {
                        self.collapse();
                    }
                }
            }
            "wall:setProvider" => {
                let p = val_str(&payload);
                if ["wallhaven", "konachan", "picsum", "bing"].contains(&p.as_str()) {
                    self.store.s.online_provider = p;
                    self.store.s.online_sort = 0;
                    self.wall.online_query.clear();
                    self.store.save_settings();
                    self.load_online_wallpapers(true);
                }
            }
            "wall:setSort" => {
                self.store.s.online_sort = val_i64(&payload, 0) as i32;
                self.store.save_settings();
                self.load_online_wallpapers(true);
            }
            "wall:search" => {
                self.wall.online_query = val_str(&payload);
                self.load_online_wallpapers(true);
            }
            "wall:toggleCat" => {
                let bit = val_i64(&payload, 0) as usize;
                let mut chars: Vec<char> = if self.store.s.wallhaven_categories.len() == 3 {
                    self.store.s.wallhaven_categories.chars().collect()
                } else {
                    vec!['1', '1', '1']
                };
                if bit < 3 {
                    chars[bit] = if chars[bit] == '1' { '0' } else { '1' };
                    if chars.contains(&'1') {
                        self.store.s.wallhaven_categories = chars.into_iter().collect();
                        self.store.save_settings();
                        if self.overlay == "wallpaper" && self.wall.tab == "online" {
                            self.load_online_wallpapers(true);
                        } else {
                            self.push_wallpapers();
                        }
                        self.push_settings();
                    }
                }
            }
            "wall:togglePurity" => {
                let bit = val_i64(&payload, 0) as usize;
                let mut chars: Vec<char> = purity_bits(&self.store.s).chars().collect();
                if bit < 3 && chars.len() == 3 {
                    chars[bit] = if chars[bit] == '1' { '0' } else { '1' };
                    if chars.contains(&'1') {
                        self.store.s.wallhaven_purity_bits = chars.into_iter().collect();
                        self.store.save_settings();
                        if self.overlay == "wallpaper" && self.wall.tab == "online" {
                            self.load_online_wallpapers(true);
                        } else {
                            self.push_wallpapers();
                        }
                        self.push_settings();
                    }
                }
            }
            "wall:loadMore" => {
                if self.wall.online_has_more && !self.wall.online_loading {
                    self.load_online_wallpapers(false);
                }
            }
            "wall:retryOnline" => {
                self.load_online_wallpapers(true);
            }
            "wall:downloadOnline" => {
                let idx = payload
                    .get("idx")
                    .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)))
                    .unwrap_or(0) as usize;
                let apply = payload
                    .get("apply")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let Some(item) = self.wall.online_items.get(idx).cloned() else {
                    return;
                };
                let dl_key = format!("{}:{}", item.provider, item.id);
                if self.wall.download_prog.contains_key(&dl_key) {
                    return;
                }
                self.wall.download_prog.insert(dl_key, 0.01);
                self.push_wallpapers();

                let dir = PathBuf::from(&self.store.s.wallpaper_dir);
                let sink = self.sink.clone();
                let prov = item.provider.clone();
                let id = item.id.clone();
                thread::spawn(move || {
                    let sink_p = sink.clone();
                    let prov_p = prov.clone();
                    let id_p = id.clone();
                    let res = download_online_wall(&item, &dir, move |frac| {
                        sink_p.send(AppEvent::OnlineWallDownloadProgress {
                            provider: prov_p.clone(),
                            id: id_p.clone(),
                            frac,
                        });
                    });
                    sink.send(AppEvent::OnlineWallDownloaded {
                        provider: prov,
                        id,
                        apply,
                        result: res,
                    });
                });
            }
            "wall:openPage" => {
                let u = val_str(&payload);
                if !u.is_empty() {
                    shell_open(&u);
                }
            }

            // ================================================================
            // Settings Window Actions
            // ================================================================
            "settings:open" => {
                let sec = val_str(&payload);
                self.open_settings(if sec.is_empty() { None } else { Some(&sec) });
            }
            "settings:close" => {
                self.settings_open = false;
                self.store.save_settings();
                self.push_windows();
            }
            // The sidebar changed the open section: remember it, so the next push of the windows
            // data carries it (no push of its own, the window already shows it).
            "settings:section" => {
                let sec = val_str(&payload);
                if !sec.is_empty() {
                    self.settings_section = sec;
                }
            }
            "settings:set" => {
                let key = payload
                    .get("key")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let raw_v = match payload.get("value") {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Bool(b)) => b.to_string(),
                    Some(Value::Number(n)) => n.to_string(),
                    _ => String::new(),
                };
                if key == "WallhavenKeyPlain" {
                    self.store.s.wallhaven_key_enc = protect(&raw_v);
                    self.store.save_settings();
                    self.push_settings();
                    self.invalidate_online_wallpapers();
                    return;
                }
                if key == "WallhavenPurity" {
                    if let Ok(ch) = raw_v.parse::<i32>() {
                        self.store.s.wallhaven_purity = ch;
                        self.store.s.wallhaven_purity_bits = purity_from_choice(ch).to_string();
                        self.store.save_settings();
                        self.push_settings();
                        self.invalidate_online_wallpapers();
                        return;
                    }
                }
                if key == "DoNotDisturb" {
                    let on = matches!(raw_v.as_str(), "true" | "1");
                    self.set_do_not_disturb(on);
                    return;
                }
                if self.store.s.set_by_name(&key, &raw_v) {
                    // Geometry sliders fire on every mouse move while dragged: refreshing every
                    // slice (shelf re-extracts shell thumbnails, wallpapers, AI...) and writing
                    // settings.json each time froze the main thread. Only the island and the
                    // settings page depend on these, and the disk write is debounced.
                    if matches!(
                        key.to_ascii_lowercase().as_str(),
                        "offsetx" | "offsety" | "scale" | "expandedwidth" | "size"
                    ) {
                        self.settings_save_due = Some(now + Duration::from_millis(500));
                        self.push_settings();
                        self.push_island();
                        self.update_topology();
                        return;
                    }
                    if matches!(
                        key.to_ascii_lowercase().as_str(),
                        "weathercity" | "weatherfahrenheit"
                    ) {
                        // only Home and the settings page show it; fetch for the new city now
                        self.store.save_settings();
                        self.reset_weather();
                        return;
                    }
                    if key.eq_ignore_ascii_case("Lyrics") {
                        self.store.save_settings();
                        self.reset_lyrics();
                        self.push_settings();
                        return;
                    }
                    if key.eq_ignore_ascii_case("LyricsDelay") {
                        // clicked a few times in a row: one write; only lyrics depend on it
                        self.settings_save_due = Some(now + Duration::from_millis(600));
                        self.push_settings();
                        self.push_lyrics();
                        self.update_pill_lyric(now);
                        return;
                    }
                    if key.eq_ignore_ascii_case("ClipHistory") && !self.store.s.clip_history {
                        // off means forgotten, not hidden
                        self.clips.clear();
                        self.publish_shelf();
                    }
                    if key.eq_ignore_ascii_case("LinuxWinKeys") {
                        if let (Some(host), Some(wk)) = (&self.msg_host, &mut self.winkeys) {
                            wk.apply(host.hwnd, self.store.s.linux_win_keys);
                        }
                    }
                    let online_changed = matches!(
                        key.to_ascii_lowercase().as_str(),
                        "onlineprovider"
                            | "onlinesort"
                            | "wallhavenpuritybits"
                            | "wallhavencategories"
                            | "wallhavenatleast"
                    );
                    if key.eq_ignore_ascii_case("OnlineProvider") {
                        self.wall.online_query.clear();
                    }
                    self.store.save_settings();
                    self.push_theme();
                    self.push_settings();
                    self.push_timer();
                    self.push_shelf();
                    self.push_ai();
                    if online_changed {
                        self.invalidate_online_wallpapers();
                    } else {
                        self.push_wallpapers();
                    }
                    self.push_island();
                    self.update_topology();
                }
            }
            "settings:setStartup" => {
                let on = val_bool(&payload, false);
                let exe = if installer::is_installed() {
                    Some(installer::installed_exe())
                } else {
                    None
                };
                set_startup(on, exe.as_deref());
                self.push_settings();
                self.push_windows();
            }
            "settings:previewWelcome" => {
                self.preview_welcome();
            }
            "settings:sampleEvent" => {
                let acc = self.tokens().accent.to_qml();
                let dur = self.store.s.system_ms.max(1500) as u64;
                self.post_toast(ToastEvent {
                    key: "sample".into(),
                    kind: "system".into(),
                    priority: PRI_SYSTEM,
                    queueable: false,
                    duration_ms: dur,
                    glyph: "\u{E945}".into(),
                    accent: acc,
                    title: "Motion preview".into(),
                    subtitle: "Spring physics & transitions live".into(),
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
            "settings:resetCustomTheme" => {
                self.store.s.custom_accent = "#7aa2f7".into();
                self.store.s.custom_accent2 = "#bb9af7".into();
                self.store.s.tint_hue = 0.64;
                self.store.s.tint_strength = 0.25;
                self.store.s.depth = 0.4;
                self.store.save_settings();
                self.push_theme();
                self.push_settings();
            }
            "settings:resetPos" => {
                self.store.s.offset_x = 0;
                self.store.s.offset_y = 0;
                self.settings_save_due = None;
                self.store.save_settings();
                self.push_settings();
                self.push_island();
                self.update_topology();
            }
            "settings:movePage" => {
                let k = payload.get("key").and_then(|v| v.as_str()).unwrap_or("");
                let dir = payload.get("dir").and_then(|v| v.as_i64()).unwrap_or(0) as isize;
                let mut order = self.ordered_pages(true);
                if let Some(pos) = order.iter().position(|x| x == k) {
                    let next = pos as isize + dir;
                    if next >= 0 && (next as usize) < order.len() {
                        order.swap(pos, next as usize);
                        self.store.s.page_order = order;
                        self.store.save_settings();
                        self.push_settings();
                        self.push_island();
                    }
                }
            }
            "settings:togglePageVis" => {
                let k = val_str(&payload);
                if k != "home" && ALL_PAGES.contains(&k.as_str()) {
                    if let Some(pos) = self.store.s.hidden_pages.iter().position(|x| x == &k) {
                        self.store.s.hidden_pages.remove(pos);
                    } else {
                        self.store.s.hidden_pages.push(k);
                    }
                    self.store.save_settings();
                    self.push_settings();
                    self.push_island();
                }
            }
            "settings:resetPages" => {
                self.store.s.page_order.clear();
                self.store.s.hidden_pages.clear();
                self.store.save_settings();
                self.push_settings();
                self.push_island();
            }
            "settings:toggleHomeTile" => {
                let id = val_str(&payload);
                let mut tiles = self.active_home_shortcuts();
                if let Some(pos) = tiles.iter().position(|x| x == &id) {
                    if tiles.len() > 1 {
                        tiles.remove(pos);
                    }
                } else if tiles.len() < 5 {
                    tiles.push(id);
                }
                self.store.s.home_tiles = tiles;
                self.store.save_settings();
                self.push_settings();
                self.push_island();
            }
            "settings:resetHomeTiles" => {
                self.store.s.home_tiles.clear();
                self.store.save_settings();
                self.push_settings();
                self.push_island();
            }
            "settings:toggleSystemEventsMaster" => {
                let on = val_bool(&payload, true);
                self.store.s.ev_volume = on;
                self.store.s.ev_brightness = on;
                self.store.s.ev_charging = on;
                self.store.s.ev_low_battery = on;
                self.store.s.ev_network = on;
                self.store.s.ev_bluetooth = on;
                self.store.s.ev_display = on;
                self.store.s.ev_mic = on;
                self.store.s.ev_clipboard = on;
                self.store.save_settings();
                self.push_settings();
            }
            "settings:setMutedCsv" => {
                let csv = val_str(&payload);
                self.store.s.notify_muted = csv
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                self.store.save_settings();
                self.push_settings();
            }
            "settings:toggleMuteApp" => {
                let app = val_str(&payload);
                if !app.is_empty() {
                    let low = app.to_ascii_lowercase();
                    if let Some(pos) = self
                        .store
                        .s
                        .notify_muted
                        .iter()
                        .position(|m| low.contains(&m.to_ascii_lowercase()))
                    {
                        self.store.s.notify_muted.remove(pos);
                    } else {
                        self.store.s.notify_muted.push(app);
                    }
                    self.store.save_settings();
                    self.push_settings();
                }
            }
            "settings:setHotkey" => {
                let id = payload
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let combo = payload
                    .get("combo")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if !id.is_empty() {
                    self.store.s.hotkeys.insert(id, combo);
                    if let Some(host) = &self.msg_host {
                        self.hotkeys.apply(host.hwnd, &self.store.s.hotkeys);
                    }
                    self.store.save_settings();
                    self.push_settings();
                }
            }
            "settings:resetHotkey" => {
                let id = val_str(&payload);
                if let Some(&(_, def_c, _)) = DEFAULT_HOTKEYS.iter().find(|&&(k, _, _)| k == id) {
                    self.store.s.hotkeys.insert(id, def_c.to_string());
                    if let Some(host) = &self.msg_host {
                        self.hotkeys.apply(host.hwnd, &self.store.s.hotkeys);
                    }
                    self.store.save_settings();
                    self.push_settings();
                }
            }
            "settings:resetAllHotkeys" => {
                for &(id, def_c, _) in DEFAULT_HOTKEYS {
                    self.store.s.hotkeys.insert(id.to_string(), def_c.to_string());
                }
                if let Some(host) = &self.msg_host {
                    self.hotkeys.apply(host.hwnd, &self.store.s.hotkeys);
                }
                self.store.save_settings();
                self.push_settings();
            }
            "settings:reindexApps" => {
                self.apps.reindex(self.sink.clone());
            }
            "settings:resetLaunchCounts" => {
                self.store.s.launch_counts.clear();
                self.store.save_settings();
            }
            "settings:openDataDir" => {
                let _ = Command::new("explorer.exe").arg(data_dir()).spawn();
            }
            "settings:openUrl" => {
                let u = val_str(&payload);
                if !u.is_empty() {
                    shell_open(&u);
                }
            }
            "settings:restart" => {
                self.restart_app();
            }
            "settings:party" => {
                self.trigger_party();
            }

            // ================================================================
            // Setup Wizard & Updater
            // ================================================================
            "wizard:open" => {
                let step = val_i64(&payload, 0) as i32;
                self.open_wizard(step);
            }
            "wizard:setStep" => {
                self.wizard_step = val_i64(&payload, 0).clamp(0, 7) as i32;
                self.push_windows();
            }
            "wizard:install" => {
                let do_inst = payload
                    .get("doInstall")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let desk = payload
                    .get("desktop")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let start_win = payload
                    .get("startup")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                if do_inst && !installer::running_installed() {
                    if let Err(e) = installer::install(desk) {
                        log_write(&format!("wizard install error: {}", e));
                    } else {
                        set_startup(start_win, Some(&installer::installed_exe()));
                    }
                } else {
                    set_startup(start_win, None);
                }
                self.wizard_step = 2;
                self.push_windows();
                self.push_settings();
            }
            "wizard:finish" => {
                let completed = val_bool(&payload, false);
                self.store.s.setup_done = true;
                self.store.save_settings();
                self.wizard_open = false;
                self.push_windows();
                if completed {
                    self.expand(Some("home"), true);
                }
            }
            "updater:check" => {
                if let Some(u) = &self.updater {
                    u.check_async(false);
                }
            }
            "updater:install" => {
                if let Some(u) = &self.updater {
                    u.install_async();
                }
            }
            _ => {}
        }
    }

    pub fn open_settings(&mut self, section: Option<&str>) {
        if let Some(sec) = section {
            let low = sec.to_ascii_lowercase();
            let norm = match low.as_str() {
                "island" => "size",
                "appearance" => "look",
                "notifications" => "events",
                other => other,
            };
            self.settings_section = norm.to_string();
            if norm == "about" {
                if let Some(u) = &self.updater {
                    if !u.is_busy() {
                        u.check_async(false);
                    }
                }
            }
        }
        self.settings_open = true;
        self.push_settings();
        self.push_windows();
    }

    pub fn open_wizard(&mut self, step: i32) {
        self.settings_open = false;
        self.wizard_open = true;
        self.wizard_step = step.clamp(0, 7);
        self.push_windows();
    }

    /// Copies a history entry again; the user pastes it where they like. The island closes, which
    /// hands focus back to the app it was opened over (so Ctrl+V works right away), and says what
    /// was copied (dots for a password).
    pub fn copy_clip(&mut self, id: u64) {
        let Some(e) = self.clips.by_id(id) else {
            return;
        };
        let (text, secret) = (e.text.clone(), e.secret);
        // our own write: no second "Copied" note from the clipboard listener
        self.suppress_clip_until = Instant::now() + Duration::from_millis(1200);
        crate::clipboard::write(&text, secret);
        // it's the newest copy now
        if self.clips.push(text.clone(), secret, chrono::Local::now()) {
            self.publish_shelf();
        }
        self.collapse();
        let acc = self.tokens().accent.to_qml();
        self.post_toast(ToastEvent {
            key: "clip".into(),
            kind: "system".into(),
            priority: PRI_NOTIFICATION,
            queueable: false,
            duration_ms: 1800,
            glyph: "\u{E8C8}".into(),
            accent: acc,
            title: if secret { "Password copied".into() } else { "Copied from history".into() },
            subtitle: if secret {
                format!("{}  ·  hidden", crate::clipboard::MASK)
            } else {
                crate::clipboard::summary(&text, false, 48)
            },
            body: String::new(),
            app_name: String::new(),
            value: 0.0,
            value_text: String::new(),
            interactive_slider: String::new(),
            icon_url: String::new(),
            count: 1,
            started_at: Instant::now(),
            remain_ms: 1800,
            click_action: ToastAction::None,
        });
    }

    pub fn start_timer_secs(&mut self, secs: f64) {
        // a plain countdown (presets, the launcher, --ipc): ends any Focus session
        self.timer.focus = None;
        self.run_countdown(secs);
    }

    fn run_countdown(&mut self, secs: f64) {
        let s = secs.max(1.0);
        self.timer.total_secs = s;
        self.timer.rem_secs = s;
        self.timer.running = true;
        self.timer.paused = false;
        self.timer.last_tick = Instant::now();
        self.push_timer();
        self.push_island();
    }

    pub fn focus_phase_secs(&self, phase: FocusPhase) -> f64 {
        let s = &self.store.s;
        let mins = match phase {
            FocusPhase::Focus => s.focus_mins,
            FocusPhase::Break => s.break_mins,
            FocusPhase::LongBreak => s.long_break_mins,
        };
        (mins.max(1) as f64) * 60.0
    }

    pub fn start_focus_session(&mut self) {
        let rounds = self.store.s.focus_rounds.clamp(1, 12);
        self.timer.focus = Some(FocusSession {
            phase: FocusPhase::Focus,
            round: 1,
            rounds,
        });
        let secs = self.focus_phase_secs(FocusPhase::Focus);
        self.run_countdown(secs);
    }

    /// Moves a Focus session on to its next phase: its countdown ran out (`skipped` false: chime and
    /// tell the user) or Skip was pressed. Focus → break → focus … and after the last round a long
    /// break (unless it's set to 0), then the session is complete.
    pub fn advance_focus(&mut self, skipped: bool) {
        let Some(f) = self.timer.focus.clone() else {
            return;
        };
        let t = self.tokens();
        let Some(f_next) = f.next(self.store.s.long_break_mins > 0) else {
            let focused = f.rounds * self.store.s.focus_mins.max(1);
            self.timer.focus = None;
            self.timer.running = false;
            self.timer.paused = false;
            self.timer.rem_secs = 0.0;
            self.push_timer();
            self.push_island();
            if !skipped && self.store.s.timer_sound {
                play_chime_sound();
            }
            self.post_toast(ToastEvent {
                key: "focus-phase".into(),
                kind: "system".into(),
                priority: PRI_SYSTEM,
                queueable: true,
                duration_ms: 5200,
                glyph: "check".into(),
                accent: t.green.to_qml(),
                title: "Focus session complete".into(),
                subtitle: format!(
                    "{} round{} · {} of focus",
                    f.rounds,
                    if f.rounds == 1 { "" } else { "s" },
                    fmt_minutes(focused)
                ),
                body: String::new(),
                app_name: String::new(),
                value: 0.0,
                value_text: String::new(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: Instant::now(),
                remain_ms: 5200,
                click_action: ToastAction::None,
            });
            return;
        };
        let (phase, rounds, round) = (f_next.phase, f_next.rounds, f_next.round);
        self.timer.focus = Some(f_next);
        let secs = self.focus_phase_secs(phase);
        self.run_countdown(secs);
        if !skipped && !self.store.s.focus_auto_next {
            // waits at the start of the next phase for a click on Resume
            self.timer.paused = true;
            self.push_timer();
            self.push_island();
        }
        let accent = if phase == FocusPhase::Focus {
            t.orange.to_qml()
        } else {
            t.green.to_qml()
        };
        qt::emit_mini_ping(&accent);
        if skipped {
            return;
        }
        if self.store.s.timer_sound {
            play_chime_sound();
        }
        let mins = (secs / 60.0).round() as i32;
        let (glyph, title, subtitle) = match phase {
            FocusPhase::Focus => (
                "focus",
                format!("Back to focus · round {} of {}", round, rounds),
                format!("{} of focus", fmt_minutes(mins)),
            ),
            FocusPhase::Break => (
                "caffeine",
                "Time for a break".to_string(),
                format!("{} · round {} of {} done", fmt_minutes(mins), round, rounds),
            ),
            FocusPhase::LongBreak => (
                "caffeine",
                "Long break, well earned".to_string(),
                format!("{} · all {} rounds done", fmt_minutes(mins), rounds),
            ),
        };
        let subtitle = if self.store.s.focus_auto_next {
            subtitle
        } else {
            format!("{} · resume when ready", subtitle)
        };
        self.post_toast(ToastEvent {
            key: "focus-phase".into(),
            kind: "system".into(),
            priority: PRI_SYSTEM,
            queueable: true,
            duration_ms: 4200,
            glyph: glyph.into(),
            accent,
            title,
            subtitle,
            body: String::new(),
            app_name: String::new(),
            value: 0.0,
            value_text: String::new(),
            interactive_slider: String::new(),
            icon_url: String::new(),
            count: 1,
            started_at: Instant::now(),
            remain_ms: 4200,
            click_action: ToastAction::None,
        });
    }

    pub fn toggle_timer_pause(&mut self) {
        if !self.timer.running {
            return;
        }
        self.timer.paused = !self.timer.paused;
        self.timer.last_tick = Instant::now();
        self.push_timer();
        self.push_island();
    }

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

    pub fn add_shelf_paths(&mut self, paths: &[String]) {
        let cap = self.store.s.shelf_max.max(1) as usize;
        for raw in paths {
            if self.store.s.shelf_items.len() >= cap {
                break;
            }
            let p = Path::new(raw);
            if !(p.is_file() || p.is_dir()) {
                continue;
            }
            if !self
                .store
                .s
                .shelf_items
                .iter()
                .any(|ex| ex.eq_ignore_ascii_case(raw))
            {
                self.store.s.shelf_items.push(raw.clone());
            }
        }
        self.store.save_settings();
        self.push_shelf();
        self.push_island();
    }

    fn execute_launch_action(&mut self, act: LaunchAction) {
        match act {
            LaunchAction::OpenApp { name: _, path } => {
                launch_app_entry(&path, &mut self.store.s);
                self.store.save_settings();
                self.collapse();
            }
            LaunchAction::OpenUrl(url) => {
                shell_open(&url);
                self.collapse();
            }
            LaunchAction::RunCmd(cmd) => {
                run_terminal_cmd(&cmd);
                self.collapse();
            }
            LaunchAction::CopyCalc(ans) => {
                self.suppress_clip_until = Instant::now() + Duration::from_millis(1200);
                copy_utf16_clipboard(&ans);
                self.collapse();
            }
            LaunchAction::OpenSettings => {
                self.collapse();
                self.open_settings(None);
            }
            LaunchAction::OpenWallpaper => {
                self.open_overlay("wallpaper");
            }
            LaunchAction::OpenPage(p) => {
                self.expand(Some(p), true);
            }
            LaunchAction::StartTimerMins(mins) => {
                self.start_timer_secs((mins as f64) * 60.0);
                self.expand(Some("timer"), true);
            }
        }
    }

    pub fn execute_hotkey_action(&mut self, act: &str) {
        match act {
            "toggle" => {
                if self.expanded || !self.overlay.is_empty() {
                    self.collapse();
                } else {
                    self.expand(None, true);
                }
            }
            "launcher" => {
                if self.overlay == "launcher" {
                    self.collapse();
                } else {
                    self.open_overlay("launcher");
                }
            }
            "wallpaper" => {
                if self.overlay == "wallpaper" {
                    self.collapse();
                } else {
                    self.open_overlay("wallpaper");
                }
            }
            "pauseTimer" => self.toggle_timer_pause(),
            "dismiss" => self.dismiss_toast(),
            "settings" => {
                if self.settings_open {
                    self.settings_open = false;
                    self.push_windows();
                } else {
                    self.open_settings(None);
                }
            }
            page if ALL_PAGES.contains(&page) => {
                if self.expanded && self.current_page == page {
                    self.collapse();
                } else {
                    self.expand(Some(page), true);
                }
            }
            _ => {}
        }
    }

    // ========================================================================
    // Full `--ipc` command handler (the same commands as v1, so existing scripts keep working)
    // ========================================================================
    pub fn handle_ipc(&mut self, parts: &[String]) {
        let Some(cmd_raw) = parts.first() else { return };
        let cmd = cmd_raw.trim().to_ascii_lowercase();
        let arg1 = parts.get(1).map(|s| s.as_str()).unwrap_or("");
        let rest = if parts.len() > 1 {
            parts[1..].join(" ")
        } else {
            String::new()
        };

        match cmd.as_str() {
            "toggle" => self.execute_hotkey_action("toggle"),
            "expand" => {
                let p = if !arg1.is_empty() && ALL_PAGES.contains(&arg1) {
                    Some(arg1)
                } else {
                    None
                };
                self.expand(p, true);
            }
            "show" => {
                let p = if !arg1.is_empty() && ALL_PAGES.contains(&arg1) {
                    Some(arg1)
                } else {
                    None
                };
                self.expand(p, false);
            }
            "collapse" => self.collapse(),
            "dismiss" => self.dismiss_toast(),
            "page" => {
                if ALL_PAGES.contains(&arg1) {
                    self.expand(Some(arg1), true);
                }
            }
            "launcher" => {
                self.open_overlay("launcher");
                if !rest.is_empty() {
                    self.launcher_query = rest;
                    self.push_launcher();
                    self.push_island();
                }
            }
            "wallpaper" => {
                if arg1 == "online" || arg1 == "local" {
                    self.wall.tab = arg1.to_string();
                }
                self.open_overlay("wallpaper");
            }
            "wallsearch" => {
                self.wall.tab = "online".to_string();
                self.wall.online_query = rest;
                self.wall.online_loading = true;
                self.open_overlay("wallpaper");
                self.load_online_wallpapers(true);
            }
            "settings" => {
                self.open_settings(if arg1.is_empty() { None } else { Some(arg1) });
            }
            "settings-search" => {
                self.open_settings(None);
                qt::emit_settings_search(&rest);
            }
            "closesettings" => {
                self.settings_open = false;
                self.push_windows();
            }
            // Close the setup wizard without marking setup as done (like its "Skip" button would).
            "closesetup" => {
                self.wizard_open = false;
                self.push_windows();
            }
            "setup" => {
                let st = arg1.parse::<i32>().unwrap_or(0);
                self.open_wizard(st);
            }
            "caffeine" => {
                let on = match arg1 {
                    "on" | "1" | "true" => true,
                    "off" | "0" | "false" => false,
                    _ => !self.caffeine,
                };
                self.set_caffeine(on);
            }
            "timer" => match arg1 {
                "toggle" => self.toggle_timer_pause(),
                "focus" => self.start_focus_session(),
                "skip" => {
                    if self.timer.running && self.timer.focus.is_some() {
                        self.advance_focus(true);
                    }
                }
                // ends the running phase now, as if its countdown had run out (chime + toast)
                "next" => {
                    if self.timer.running && self.timer.focus.is_some() {
                        self.advance_focus(false);
                    }
                }
                "cancel" => {
                    self.timer.focus = None;
                    self.timer.running = false;
                    self.push_timer();
                    self.push_island();
                }
                other => {
                    if let Ok(secs) = other.parse::<f64>() {
                        self.start_timer_secs(secs);
                    }
                }
            },
            "todo" => {
                if !rest.trim().is_empty() {
                    self.dispatch_qml_action("todo:add", Value::String(rest));
                }
            }
            "todotoggle" => {
                if let Ok(idx) = arg1.parse::<i64>() {
                    self.dispatch_qml_action("todo:toggle", Value::from(idx));
                }
            }
            "todoclear" => self.dispatch_qml_action("todo:clearDone", Value::Null),
            "shelf" => {
                if arg1 == "clear" {
                    self.store.s.shelf_items.clear();
                    self.store.save_settings();
                    self.push_shelf();
                    self.push_island();
                } else if parts.len() > 1 {
                    self.add_shelf_paths(&parts[1..]);
                }
            }
            "ai" => match arg1 {
                "new" => self.dispatch_qml_action("ai:newChat", Value::Null),
                "send" if parts.len() > 2 => {
                    let msg = parts[2..].join(" ");
                    self.expand(Some("ai"), true);
                    self.dispatch_qml_action("ai:send", Value::String(msg));
                }
                "attach" if parts.len() > 2 => {
                    for f in &parts[2..] {
                        if let Some(saved) = save_image_file(f) {
                            self.ai_pending_images.push(saved);
                        }
                    }
                    self.expand(Some("ai"), true);
                    self.push_ai();
                }
                _ => self.expand(Some("ai"), true),
            },
            "game" => {
                self.expand(Some("games"), true);
                if !arg1.is_empty() {
                    self.games
                        .open_game(arg1, &self.sink, &mut self.store.s, Instant::now());
                    self.push_games();
                    self.push_island();
                }
            }
            // Run a game action as the UI would, e.g. `gameact blocks:drop`, `gameact merge:move:1`,
            // `gameact mines:cell:40 [right]`, `gameact sd:pad:5`.
            "gameact" => {
                if !arg1.is_empty() {
                    let right = parts.get(2).map(|s| s == "right").unwrap_or(false);
                    self.dispatch_qml_action("game:action", serde_json::json!({ "id": arg1, "right": right }));
                }
            }
            "theme" => {
                if !arg1.is_empty() {
                    self.store.s.palette = arg1.to_string();
                    self.store.save_settings();
                    self.push_theme();
                    self.push_settings();
                }
            }
            "set" => {
                if parts.len() >= 3 {
                    let val = parts[2..].join(" ");
                    if self.store.s.set_by_name(arg1, &val) {
                        let online_changed = matches!(
                            arg1.to_ascii_lowercase().as_str(),
                            "onlineprovider"
                                | "onlinesort"
                                | "wallhavenpurity"
                                | "wallhavenpuritybits"
                                | "wallhavencategories"
                                | "wallhavenatleast"
                        );
                        if arg1.eq_ignore_ascii_case("OnlineProvider") {
                            self.wall.online_query.clear();
                        }
                        self.store.save_settings();
                        if online_changed {
                            self.invalidate_online_wallpapers();
                        }
                        self.push_all_slices();
                    }
                }
            }
            "event" => {
                let title = if arg1.is_empty() {
                    "Dynamic Island"
                } else {
                    arg1
                };
                let sub = parts.get(2).cloned().unwrap_or_default();
                let dur = self.store.s.system_ms.max(1500) as u64;
                let acc = self.tokens().accent.to_qml();
                self.post_toast(ToastEvent {
                    key: "ipc-event".into(),
                    kind: "system".into(),
                    priority: PRI_SYSTEM,
                    queueable: true,
                    duration_ms: dur,
                    glyph: "\u{E7E7}".into(),
                    accent: acc,
                    title: title.to_string(),
                    subtitle: sub,
                    body: String::new(),
                    app_name: String::new(),
                    value: 0.0,
                    value_text: String::new(),
                    interactive_slider: String::new(),
                    icon_url: String::new(),
                    count: 1,
                    started_at: Instant::now(),
                    remain_ms: dur,
                    click_action: ToastAction::None,
                });
            }
            // `snap <dir> [prefix]`: README screenshots of every visible window, alpha kept.
            // Only with DI_DEBUG=1, so a normal install never writes files on request.
            "snap" => {
                if crate::app_info::debug_enabled() && !arg1.is_empty() {
                    let prefix = parts.get(2).map(|s| s.as_str()).unwrap_or("");
                    qt::snap(arg1, prefix);
                }
            }
            "welcome" => self.preview_welcome(),
            "party" => self.trigger_party(),
            "simulate" => self.simulate_event(arg1),
            "fs" => {
                self.fs_override = match arg1 {
                    "on" => Some(true),
                    "off" => Some(false),
                    _ => None,
                };
                self.update_topology();
            }
            "minipeek" => {
                if arg1 != "off" {
                    self.mini_peek_hold_until = Some(Instant::now() + Duration::from_secs(4));
                } else {
                    self.mini_peek_hold_until = None;
                }
            }
            "miniping" => {
                qt::emit_mini_ping(&self.tokens().accent.to_qml());
            }
            "winkey" => {
                if !arg1.is_empty() {
                    if let Some(wk) = &mut self.winkeys {
                        if wk.execute(arg1, self.island_hwnd, &self.store.s) {
                            self.open_overlay("launcher");
                        }
                    }
                }
            }
            "update" => {
                if let Some(u) = &self.updater {
                    if arg1 == "install" {
                        u.install_async();
                    } else {
                        u.check_async(true);
                    }
                }
            }
            "quit" => {
                self.store.save_settings();
                self.store.save_todos();
                qt::quit_app();
            }
            _ => {}
        }
    }

    /// "Drop to add to Shelf" while files hover over the island; stays until drop or leave.
    fn post_drop_hint(&mut self) {
        if self.active_toast.as_ref().map(|t| t.kind == "drop").unwrap_or(false) {
            return;
        }
        let now = Instant::now();
        let accent = self.tokens().accent.to_qml();
        self.post_toast(ToastEvent {
            key: "drop".into(),
            kind: "drop".into(),
            priority: PRI_DROP,
            queueable: false,
            duration_ms: 60_000,
            glyph: "\u{E896}".into(),
            accent,
            title: "Drop to add to Shelf".into(),
            subtitle: String::new(),
            body: String::new(),
            app_name: String::new(),
            value: 0.0,
            value_text: String::new(),
            interactive_slider: String::new(),
            icon_url: String::new(),
            count: 1,
            started_at: now,
            remain_ms: 60_000,
            click_action: ToastAction::None,
        });
    }

    fn clear_drop_hint(&mut self) {
        if self.active_toast.as_ref().map(|t| t.kind == "drop").unwrap_or(false) {
            self.dismiss_toast();
        }
    }

    fn simulate_event(&mut self, kind: &str) {
        let now = Instant::now();
        let t = self.tokens();
        match kind {
            "volume" => self.show_volume_osd(0.68, false),
            "brightness" => self.show_brightness_osd(75),
            "charging" => self.post_toast(ToastEvent {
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
                value: 0.72,
                value_text: "72%".into(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: now,
                remain_ms: 3200,
                click_action: ToastAction::None,
            }),
            "track" => self.post_toast(ToastEvent {
                key: "track".into(),
                kind: "track".into(),
                priority: PRI_TRACK,
                queueable: false,
                duration_ms: 3000,
                glyph: "\u{E8D6}".into(),
                accent: t.accent.to_qml(),
                title: "Midnight City".into(),
                subtitle: "M83".into(),
                body: String::new(),
                app_name: String::new(),
                value: 0.0,
                value_text: String::new(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: now,
                remain_ms: 3000,
                click_action: ToastAction::OpenPage("media"),
            }),
            "urgent" => self.post_toast(ToastEvent {
                key: "sim-urgent".into(),
                kind: "system".into(),
                priority: PRI_URGENT,
                queueable: true,
                duration_ms: 0,
                glyph: "\u{E850}".into(),
                accent: t.red.to_qml(),
                title: "Battery critical · 8%".into(),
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
            }),
            "notify" => self.post_toast(ToastEvent {
                key: "app:sim".into(),
                kind: "notify".into(),
                priority: PRI_NOTIFICATION,
                queueable: true,
                duration_ms: 5000,
                glyph: "\u{EA8F}".into(),
                accent: t.accent.to_qml(),
                title: "Alex".into(),
                subtitle: String::new(),
                body: "Are we still on for coffee at 4?".into(),
                app_name: "Discord".into(),
                value: 0.0,
                value_text: String::new(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: now,
                remain_ms: 5000,
                click_action: ToastAction::None,
            }),
            "drop" => self.post_toast(ToastEvent {
                key: "drop".into(),
                kind: "drop".into(),
                priority: PRI_DROP,
                queueable: false,
                duration_ms: 2800,
                glyph: "\u{E896}".into(),
                accent: t.accent.to_qml(),
                title: "Drop to add to Shelf".into(),
                subtitle: String::new(),
                body: String::new(),
                app_name: String::new(),
                value: 0.0,
                value_text: String::new(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: now,
                remain_ms: 2800,
                click_action: ToastAction::None,
            }),
            _ => {
                let _ = PRI_OSD;
                self.show_volume_osd(0.5, false);
            }
        }
    }
}

fn qt_key_to_vk(qt_key: i32) -> u32 {
    match qt_key {
        0x01000012 => 0x25, // Key_Left
        0x01000013 => 0x26, // Key_Up
        0x01000014 => 0x27, // Key_Right
        0x01000015 => 0x28, // Key_Down
        0x01000004 | 0x01000005 => 0x0D, // Return / Enter
        0x20 => 0x20,       // Space
        0x01000003 => 0x08, // Backspace
        0x01000007 => 0x2E, // Delete
        0x01000020 => 0x10, // Shift
        0x30..=0x39 => qt_key as u32, // '0'..'9'
        0x41..=0x5A => qt_key as u32, // 'A'..'Z'
        _ => 0,
    }
}

fn copy_utf16_clipboard(text: &str) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) {
            let ptr = GlobalLock(hmem) as *mut u16;
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                let _ = GlobalUnlock(hmem);
                let _ = SetClipboardData(13, windows::Win32::Foundation::HANDLE(hmem.0));
            }
        }
        let _ = CloseClipboard();
    }
}

/// Writes a clipboard-history entry to "Clipboard 2026-12-05 19.42.07.txt" in `dir`, for the Shelf
/// or a drag-out. Returns its path. Never for a password: those stay off the disk.
fn clip_to_file(e: &crate::clipboard::ClipEntry, dir: &Path) -> Option<String> {
    if e.secret {
        return None;
    }
    let (bytes, ext) = (e.text.replace('\n', "\r\n").into_bytes(), "txt");
    std::fs::create_dir_all(dir).ok()?;
    let stem = format!("Clipboard {}", e.at.format("%Y-%m-%d %H.%M.%S"));
    let mut path = dir.join(format!("{}.{}", stem, ext));
    let mut n = 2;
    while path.exists() {
        // the same clip saved before: reuse it if it's identical
        if std::fs::read(&path).ok().as_deref() == Some(bytes.as_slice()) {
            return Some(path.to_string_lossy().into_owned());
        }
        path = dir.join(format!("{} ({}).{}", stem, n, ext));
        n += 1;
    }
    std::fs::write(&path, &bytes).ok()?;
    Some(path.to_string_lossy().into_owned())
}
