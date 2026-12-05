//! Action dispatcher for QML (`Backend.dispatch(action, payload)`) and CLI `--ipc` commands.
//!
//! `dispatch_qml_action` routes an action by its prefix (`media:play` → `media.rs`), so each
//! page's actions live in their own file:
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
        let domain = action.split(':').next().unwrap_or("");
        match domain {
            "island" | "clipboard" | "event" | "osd" => self.act_island(action, payload, now),
            "page" | "home" | "tray" => self.act_pages(action, payload, now),
            "media" | "lyrics" => self.act_media(action, payload, now),
            "timer" => self.act_timer(action, payload, now),
            "todo" => self.act_todo(action, payload, now),
            "shelf" | "clip" => self.act_shelf(action, payload, now),
            "ai" => self.act_ai(action, payload, now),
            "game" => self.act_games(action, payload, now),
            "launcher" => self.act_launcher(action, payload, now),
            "wall" => self.act_wallpaper(action, payload, now),
            "settings" => self.act_settings(action, payload, now),
            "wizard" | "updater" => self.act_setup(action, payload, now),
            _ => {}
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
