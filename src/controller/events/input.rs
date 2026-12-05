//! Input events: --ipc, hotkeys, Win-key bindings, clipboard changes, clicks outside the island, window topology.

use super::*;
use crate::features::clipboard::{copied_summary, copied_toast};
use chrono::Local;
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, GetWindowThreadProcessId, WindowFromPoint};

impl AppController {
    pub(super) fn on_input_event(&mut self, ev: AppEvent) {
        let now = Instant::now();
        match ev {
            AppEvent::Ipc(parts) => self.handle_ipc(&parts),
            AppEvent::HotkeyPressed(id) => {
                if let Some(act) = self.svc.hotkeys.id_to_action.get(&id).cloned() {
                    self.execute_hotkey_action(&act);
                }
            }
            AppEvent::BounceHotkey => {
                let act = self.svc.winkeys.as_mut().and_then(|wk| wk.take_bounce_pending());
                if let Some(act) = act {
                    self.run_winkey(&act);
                }
            }
            AppEvent::WinKeyAction(act) => self.run_winkey(&act),
            AppEvent::ClipboardUpdated => {
                // read once: the history and the "Copied" notification both use it
                let copied = crate::clipboard::read_text();
                // history first, whatever the notification setting. A password (marked private by
                // the app that copied it) is kept too, but only ever shown as dots until revealed.
                if self.store.s.clip_history {
                    if let Some((text, secret)) = &copied {
                        if self.clip.history_mut().push(text.clone(), *secret, Local::now()) {
                            self.publish_shelf();
                        }
                    }
                }
                if self.store.s.ev_clipboard && self.clip.note_due(now) {
                    if let Some((title, sub)) = copied_summary(&copied) {
                        self.post_toast(copied_toast(title, sub, self.accent()));
                    }
                }
            }
            AppEvent::OutsideMouseDown { x, y } => {
                if self.shell.is_open() && !self.shell.island_hwnd.0.is_null() && self.is_outside_click(x, y) {
                    self.collapse();
                }
            }
            AppEvent::WindowTopologyChanged => self.update_topology(),
            _ => {}
        }
    }

    /// A Win-key binding (Linux-style shortcuts); some open the launcher.
    pub(crate) fn run_winkey(&mut self, act: &str) {
        let Some(wk) = &mut self.svc.winkeys else { return };
        if wk.execute(act, self.shell.island_hwnd, &self.store.s) {
            self.open_overlay("launcher");
        }
    }

    /// A click at (x, y) (physical px) that should close the island: not on one of our own windows
    /// (the island, its menu, Settings, the wizard), and clear of the island's content (with a
    /// margin, so a click while it morphs between page heights doesn't count).
    fn is_outside_click(&self, x: i32, y: i32) -> bool {
        let hwnd = self.shell.island_hwnd;
        unsafe {
            let hit_hwnd = WindowFromPoint(POINT { x, y });
            if !hit_hwnd.0.is_null() {
                let mut hit_pid = 0u32;
                GetWindowThreadProcessId(hit_hwnd, Some(&mut hit_pid));
                if hit_pid == std::process::id() {
                    return false;
                }
            }
            let mut wr = RECT::default();
            if GetWindowRect(hwnd, &mut wr).is_err() {
                return false;
            }
            let dpr = (GetDpiForWindow(hwnd) as f64 / 96.0).max(1.0);
            let (ix, iy, iw, ih) = self.shell.interactive_rect;
            let left = wr.left + ((ix - 14.0) * dpr) as i32;
            let top = wr.top + ((iy - 14.0) * dpr) as i32;
            let right = left + ((iw + 28.0) * dpr) as i32;
            let bottom = top + ((ih + 42.0) * dpr) as i32;
            x < left || x > right || y < top || y > bottom
        }
    }
}
