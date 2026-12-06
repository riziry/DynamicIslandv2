//! The island's navigation (the controller's own state): open or closed, pinned, hovered, which
//! page, which overlay, and the windows it lives in. Opening and closing touch most subsystems
//! (a page shown starts its work, a toast gives way), so they're coordinated here.

use super::*;
use crate::services::hotkeys::{check_fullscreen_and_overlap, primary_monitor_rects};
use std::collections::HashMap;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

pub(super) struct Shell {
    pub expanded: bool,
    pub pinned: bool,
    pub hovered: bool,
    /// "" | "launcher" | "wallpaper"
    pub overlay: String,
    pub page: String,
    /// a hidden page opened for the moment (it leaves the dock again when the island closes)
    pub transient_page: Option<String>,
    /// files were dropped on the island: the next open lands on the Shelf
    pub shelf_on_next_open: bool,
    /// Files are being dragged over the island (blocks hover-open so a drop lands on the Shelf).
    pub drag_files: bool,
    /// the window that had focus before the island opened (it gets it back on close)
    pub prev_foreground: HWND,
    pub island_hwnd: HWND,
    pub aux_hwnds: HashMap<String, HWND>,
    /// where the island's content is, in logical px (clicks outside it close the island)
    pub interactive_rect: (f64, f64, f64, f64),
}

impl Shell {
    pub fn new() -> Self {
        Self {
            expanded: false,
            pinned: false,
            hovered: false,
            overlay: String::new(),
            page: "home".to_string(),
            transient_page: None,
            shelf_on_next_open: false,
            drag_files: false,
            prev_foreground: HWND::default(),
            island_hwnd: HWND::default(),
            aux_hwnds: HashMap::new(),
            interactive_rect: (0.0, 0.0, 260.0, 48.0),
        }
    }

    /// Open on a page or showing an overlay.
    pub fn is_open(&self) -> bool {
        self.expanded || !self.overlay.is_empty()
    }

    /// Open on this page (no overlay over it).
    pub fn showing(&self, page: &str) -> bool {
        self.expanded && self.page == page
    }

    /// Remembers the window in front, to hand focus back on close.
    fn remember_foreground(&mut self) {
        if self.is_open() {
            return;
        }
        let fg = unsafe { GetForegroundWindow() };
        if !fg.0.is_null() && fg != self.island_hwnd {
            self.prev_foreground = fg;
        }
    }
}

impl AppController {
    pub fn expand(&mut self, page: Option<&str>, pin: bool) {
        // The To-do list lives in its floating window right now: asking for it (hotkey, IPC,
        // a Home tile) brings that window forward instead of opening a page the island doesn't have.
        if page == Some("todo") && self.store.s.todo_float {
            self.windows.ping_todo_float();
            self.push_windows();
            return;
        }
        self.shell.remember_foreground();
        self.shell.overlay.clear();
        self.toasts.clear();

        let s = &self.store.s;
        let chosen = if let Some(p) = page {
            p.to_string()
        } else if self.shell.shelf_on_next_open && !s.shelf_items.is_empty() {
            self.shell.shelf_on_next_open = false;
            "shelf".to_string()
        } else {
            match s.open_to {
                1 => "home".to_string(),
                2 if pages::ALL_PAGES.contains(&s.last_page.as_str()) => s.last_page.clone(),
                2 => "home".to_string(),
                // The page of whatever has the pill, by the pill's own rule: music while it plays
                // (a running timer then waits in its bubble, which opens the timer itself), else a
                // running timer.
                _ if self.music_has_pill(Instant::now()) => "media".to_string(),
                _ if self.timer.running() => "timer".to_string(),
                _ => "home".to_string(),
            }
        };
        // "open to last page" landing on a To-do that is floating: fall back to Home
        let chosen = if chosen == "todo" && self.store.s.todo_float { "home".to_string() } else { chosen };
        if chosen != "home" && self.store.s.hidden_pages.contains(&chosen) {
            self.shell.transient_page = Some(chosen.clone());
        }
        let prev_page = std::mem::replace(&mut self.shell.page, chosen.clone());
        self.store.s.last_page = chosen.clone();
        self.shell.expanded = true;
        self.shell.pinned = self.shell.pinned || pin;
        self.svc.watch_outside_clicks(true);

        if prev_page == "games" && chosen != "games" {
            self.games.on_page_hidden();
        } else if chosen == "games" {
            self.games.on_page_shown();
            self.push_games();
        }
        if chosen == "system" {
            self.refresh_stats();
        }
        if chosen == "ai" {
            self.ai.ensure_models(&self.store.s);
            self.push_ai();
        }

        self.push_active_event();
        self.push_island();

        if pin && (chosen == "ai" || chosen == "todo") {
            qt::emit_focus(&chosen);
        }
    }

    pub fn collapse(&mut self) {
        if !self.shell.is_open() {
            return;
        }
        if self.shell.page == "games" {
            self.games.on_page_hidden();
        }
        // a password the user revealed goes back to dots once the island closes
        if self.clip.history_mut().hide_all() {
            self.publish_shelf();
        }
        self.shell.expanded = false;
        self.shell.pinned = false;
        self.shell.overlay.clear();
        self.shell.transient_page = None;
        self.svc.watch_outside_clicks(false);
        self.toasts.pop_next(false);
        self.push_active_event();
        self.push_island();

        if !self.shell.prev_foreground.0.is_null()
            && !self.windows.settings_open()
            && !self.windows.wizard_open()
        {
            unsafe {
                let _ = SetForegroundWindow(self.shell.prev_foreground);
            }
        }
    }

    /// Opens the launcher or the wallpaper picker over the island.
    pub fn open_overlay(&mut self, mode: &str) {
        self.shell.remember_foreground();
        self.shell.expanded = false;
        self.shell.pinned = true;
        self.toasts.clear();
        self.shell.overlay = mode.to_string();
        self.svc.watch_outside_clicks(true);
        if mode == "launcher" {
            self.launcher.files_wanted(Instant::now());
            self.launcher.clear_query();
            self.push_launcher();
            self.push_island();
            qt::emit_focus("launcher");
        } else if mode == "wallpaper" {
            self.walls.refresh_local(&self.store.s.wallpaper_dir, &self.sink);
            if self.walls.online_tab()
                && self.walls.online_stale(&self.store.s.online_provider)
                && !self.walls.online_loading()
            {
                self.load_online_wallpapers(true);
            }
            self.push_wallpapers();
            self.push_island();
        }
    }

    /// Toggles an overlay from a hotkey / tray: open it, or close the island if it's showing.
    pub(super) fn toggle_overlay(&mut self, mode: &str) {
        if self.shell.overlay == mode {
            self.collapse();
        } else {
            self.open_overlay(mode);
        }
    }

    /// Checks for a fullscreen app and windows under the island (also polled every 3 s).
    pub fn update_topology(&mut self) {
        let hwnd = self.shell.island_hwnd;
        if hwnd.0.is_null() {
            return;
        }
        let s = &self.store.s;
        let (mon, _work) = primary_monitor_rects();
        let dpr = unsafe { (GetDpiForWindow(hwnd) as f64 / 96.0).max(1.0) };
        let m = island_view::size_metrics(s);
        let scale = s.scale.clamp(0.6, 1.6);
        let half_w = ((m.idle_w.max(m.act_w) * 0.5 + 16.0) * scale * dpr).round() as i32;
        let cx = (mon.left + mon.right) / 2 + ((s.offset_x as f64) * dpr).round() as i32;
        let top_h = (((if s.style == 1 { 0.0 } else { 6.0 }) + (s.offset_y.max(0) as f64) + m.ph + 6.0)
            * scale
            * dpr)
            .round() as i32;
        let zone = RECT { left: cx - half_w, top: mon.top, right: cx + half_w, bottom: mon.top + top_h };
        let aux: Vec<HWND> = self.shell.aux_hwnds.values().copied().collect();
        let (fs, overlap) = check_fullscreen_and_overlap(hwnd, &aux, zone);
        if self.presence.set_topology(fs, overlap) {
            self.push_island();
        }
    }
}
