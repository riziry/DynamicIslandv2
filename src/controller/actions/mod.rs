//! Action dispatcher for QML (`Backend.dispatch(action, payload)`) and CLI `--ipc` commands.
//!
//! `dispatch_qml_action` routes an action by its prefix (`media:play` → `media.rs`), so each
//! page's actions live in their own file. A handler reads its payload, asks the subsystem that owns
//! the state to change it, and re-publishes what changed.
//!
//! | prefix                                  | file           |
//! |-----------------------------------------|----------------|
//! | `island:` `clipboard:` `event:` `osd:`  | island.rs      |
//! | `page:` `home:` `tray:`                 | pages.rs       |
//! | `media:` `lyrics:`                      | media.rs       |
//! | `timer:`                                | timer.rs       |
//! | `todo:`                                 | todo.rs        |
//! | `shelf:` `clip:`                        | shelf.rs       |
//! | `ai:`                                   | ai.rs          |
//! | `game:`                                 | games.rs       |
//! | `launcher:`                             | launcher.rs    |
//! | `wall:`                                 | wallpaper.rs   |
//! | `settings:`                             | settings.rs    |
//! | `wizard:` `updater:`                    | setup.rs       |
//!
//! `--ipc` commands are in ipc.rs; Caffeine / Do Not Disturb in toggles.rs.

mod ai;
mod games;
mod ipc;
mod island;
mod launcher;
mod media;
mod pages;
mod settings;
mod setup;
mod shelf;
mod timer;
mod todo;
mod toggles;
mod wallpaper;

use super::AppController;
use crate::features::pages::ALL_PAGES;
use crate::features::toasts::{ToastAction, ToastEvent, PRI_SYSTEM};
use crate::qt;
use serde_json::Value;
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
        let domain = action.split(':').next().unwrap_or("");
        match domain {
            "island" | "clipboard" | "event" | "osd" => self.act_island(action, payload, now),
            "page" | "home" | "tray" => self.act_pages(action, payload),
            "media" | "lyrics" => self.act_media(action, payload, now),
            "timer" => self.act_timer(action, payload),
            "todo" => self.act_todo(action, payload),
            "shelf" | "clip" => self.act_shelf(action, payload, now),
            "ai" => self.act_ai(action, payload),
            "game" => self.act_games(action, payload, now),
            "launcher" => self.act_launcher(action, payload),
            "wall" => self.act_wallpaper(action, payload),
            "settings" => self.act_settings(action, payload, now),
            "wizard" | "updater" => self.act_setup(action, payload),
            _ => {}
        }
    }

    pub fn execute_hotkey_action(&mut self, act: &str) {
        match act {
            "toggle" => {
                if self.shell.is_open() {
                    self.collapse();
                } else {
                    self.expand(None, true);
                }
            }
            "launcher" | "wallpaper" => self.toggle_overlay(act),
            "pauseTimer" => self.toggle_timer_pause(),
            "dismiss" => self.dismiss_toast(),
            "settings" => {
                if self.windows.settings_open() {
                    self.windows.close_settings();
                    self.push_windows();
                } else {
                    self.open_settings(None);
                }
            }
            page if ALL_PAGES.contains(&page) => {
                if self.shell.showing(page) {
                    self.collapse();
                } else {
                    self.expand(Some(page), true);
                }
            }
            // a shortcut for one of your commands (config file)
            name => {
                self.run_user_command(name);
            }
        }
    }

    /// Runs one of the user's commands (config file: `commands { name = … }`). False when there's
    /// no command of that name.
    pub(crate) fn run_user_command(&mut self, name: &str) -> bool {
        let Some(line) = self.store.s.commands.get(&name.to_ascii_lowercase()).cloned() else {
            return false;
        };
        crate::app_info::log_trace(&format!("command {}: {}", name, line));
        crate::launcher::run_command_line(&line);
        true
    }
}

/// Puts text on the clipboard (the launcher's calculator answer, the Shelf's paths).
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
