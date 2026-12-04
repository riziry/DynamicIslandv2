// Global hotkeys, WH_MOUSE_LL outside-click hook, and fullscreen/window-overlap detection.
use crate::services::{AppEvent, EventSink};
use std::collections::{HashMap, HashSet};
use std::mem::size_of;
use std::sync::Mutex;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, MOD_WIN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, EnumWindows, GetClassNameW, GetCursorPos, GetForegroundWindow, GetShellWindow,
    GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SetWindowsHookExW, UnhookWindowsHookEx, EVENT_OBJECT_LOCATIONCHANGE,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
    EVENT_SYSTEM_MOVESIZEEND, GWL_EXSTYLE, HHOOK, OBJID_WINDOW, WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT,
    WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_RBUTTONDOWN, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT,
};

pub const HOTKEY_BASE_ID: i32 = 0x4100;

pub struct HotkeyManager {
    registered_ids: Vec<i32>,
    pub id_to_action: HashMap<i32, String>,
    pub failed: HashSet<String>,
}

impl HotkeyManager {
    pub fn new() -> Self {
        Self {
            registered_ids: Vec::new(),
            id_to_action: HashMap::new(),
            failed: HashSet::new(),
        }
    }

    pub fn apply(&mut self, hwnd: HWND, bindings: &HashMap<String, String>) {
        self.unregister_all(hwnd);
        self.failed.clear();
        let mut idx = 0i32;
        for (action, combo) in bindings {
            let trimmed = combo.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some((mods, vk)) = parse_hotkey(trimmed) else {
                self.failed.insert(action.clone());
                continue;
            };
            let id = HOTKEY_BASE_ID + idx;
            idx += 1;
            unsafe {
                if RegisterHotKey(hwnd, id, mods | MOD_NOREPEAT, vk).is_ok() {
                    self.registered_ids.push(id);
                    self.id_to_action.insert(id, action.clone());
                } else {
                    self.failed.insert(action.clone());
                }
            }
        }
    }

    pub fn unregister_all(&mut self, hwnd: HWND) {
        unsafe {
            for id in self.registered_ids.drain(..) {
                let _ = UnregisterHotKey(hwnd, id);
            }
        }
        self.id_to_action.clear();
    }
}

pub fn parse_hotkey(combo: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut mods = HOT_KEY_MODIFIERS(0);
    let mut vk = 0u32;
    for raw in combo.split('+') {
        let p = raw.trim().to_ascii_lowercase();
        if p.is_empty() {
            continue;
        }
        match p.as_str() {
            "alt" => mods |= MOD_ALT,
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "shift" => mods |= MOD_SHIFT,
            "win" | "super" => mods |= MOD_WIN,
            "space" => vk = 0x20,
            "tab" => vk = 0x09,
            "enter" | "return" => vk = 0x0D,
            "esc" | "escape" => vk = 0x1B,
            "back" | "backspace" => vk = 0x08,
            "delete" | "del" => vk = 0x2E,
            "insert" | "ins" => vk = 0x2D,
            "home" => vk = 0x24,
            "end" => vk = 0x23,
            "pageup" | "pgup" => vk = 0x21,
            "pagedown" | "pgdn" => vk = 0x22,
            "up" => vk = 0x26,
            "down" => vk = 0x28,
            "left" => vk = 0x25,
            "right" => vk = 0x27,
            "oemtilde" | "`" => vk = 0xC0,
            "oemminus" | "-" => vk = 0xBD,
            "oemplus" | "=" => vk = 0xBB,
            "oemquestion" | "/" => vk = 0xBF,
            _ if p.len() == 1 => {
                let ch = p.chars().next().unwrap().to_ascii_uppercase();
                if ch.is_ascii_alphanumeric() {
                    vk = ch as u32;
                }
            }
            _ if p.starts_with('d') && p.len() == 2 && p.as_bytes()[1].is_ascii_digit() => {
                vk = p.as_bytes()[1] as u32;
            }
            _ if p.starts_with('f') && p.len() <= 3 => {
                if let Ok(fn_num) = p[1..].parse::<u32>() {
                    if (1..=24).contains(&fn_num) {
                        vk = 0x70 + fn_num - 1;
                    }
                }
            }
            _ => {}
        }
    }
    if mods.0 != 0 && vk != 0 {
        Some((mods, vk))
    } else {
        None
    }
}

// ============================================================================
// WH_MOUSE_LL Outside-Click Hook (Active only while island is expanded)
// ============================================================================

static MOUSE_SINK: Mutex<Option<EventSink>> = Mutex::new(None);

unsafe extern "system" fn mouse_ll_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam.0 as u32;
        if msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN || msg == WM_MBUTTONDOWN {
            let mut pt = POINT::default();
            if GetCursorPos(&mut pt).is_ok() {
                if let Ok(guard) = MOUSE_SINK.lock() {
                    if let Some(sink) = guard.as_ref() {
                        sink.send(AppEvent::OutsideMouseDown { x: pt.x, y: pt.y });
                    }
                }
            }
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

pub struct MouseOutsideHook {
    hook: Option<HHOOK>,
}

impl MouseOutsideHook {
    pub fn new(sink: EventSink) -> Self {
        *MOUSE_SINK.lock().unwrap() = Some(sink);
        Self { hook: None }
    }

    pub fn set_active(&mut self, active: bool) {
        unsafe {
            if active && self.hook.is_none() {
                let hmod = GetModuleHandleW(None).unwrap_or_default();
                if let Ok(h) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_ll_proc), hmod, 0) {
                    self.hook = Some(h);
                }
            } else if !active {
                if let Some(h) = self.hook.take() {
                    let _ = UnhookWindowsHookEx(h);
                }
            }
        }
    }
}

impl Drop for MouseOutsideHook {
    fn drop(&mut self) {
        self.set_active(false);
    }
}

// ============================================================================
// WinEvent Hooks & Fullscreen / Island-Zone Overlap Detection
// ============================================================================

static WINEVENT_SINK: Mutex<Option<EventSink>> = Mutex::new(None);
static MOVE_HOOK: Mutex<isize> = Mutex::new(0);

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_obj: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if event == EVENT_SYSTEM_FOREGROUND {
        rebind_foreground_move_hook(hwnd);
    } else if event == EVENT_OBJECT_LOCATIONCHANGE {
        if id_obj != OBJID_WINDOW.0 || hwnd != GetForegroundWindow() {
            return;
        }
    }
    if let Ok(guard) = WINEVENT_SINK.lock() {
        if let Some(sink) = guard.as_ref() {
            sink.send(AppEvent::WindowTopologyChanged);
        }
    }
}

unsafe fn rebind_foreground_move_hook(fg: HWND) {
    let mut guard = MOVE_HOOK.lock().unwrap();
    if *guard != 0 {
        let _ = UnhookWinEvent(HWINEVENTHOOK(*guard as *mut _));
        *guard = 0;
    }
    if !fg.0.is_null() {
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid != 0 {
            let h = SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(win_event_proc),
                pid,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            *guard = h.0 as isize;
        }
    }
}

pub struct WindowTopologyWatcher {
    hooks: Vec<HWINEVENTHOOK>,
}

impl WindowTopologyWatcher {
    pub fn new(sink: EventSink) -> Self {
        *WINEVENT_SINK.lock().unwrap() = Some(sink);
        let mut hooks = Vec::new();
        unsafe {
            for (min_ev, max_ev) in [
                (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
                (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
                (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            ] {
                let h = SetWinEventHook(
                    min_ev,
                    max_ev,
                    None,
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );
                if !h.0.is_null() {
                    hooks.push(h);
                }
            }
            rebind_foreground_move_hook(GetForegroundWindow());
        }
        Self { hooks }
    }
}

impl Drop for WindowTopologyWatcher {
    fn drop(&mut self) {
        unsafe {
            for h in self.hooks.drain(..) {
                let _ = UnhookWinEvent(h);
            }
            let mut guard = MOVE_HOOK.lock().unwrap();
            if *guard != 0 {
                let _ = UnhookWinEvent(HWINEVENTHOOK(*guard as *mut _));
                *guard = 0;
            }
        }
    }
}

pub fn primary_monitor_rects() -> (RECT, RECT) {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            (mi.rcMonitor, mi.rcWork)
        } else {
            let fallback = RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            };
            (fallback, fallback)
        }
    }
}

/// Checks `(is_fullscreen_on_island_monitor, any_app_window_overlapping_island_zone)`.
pub fn check_fullscreen_and_overlap(
    island_hwnd: HWND,
    aux_hwnds: &[HWND],
    island_zone: RECT,
) -> (bool, bool) {
    unsafe {
        let island_mon = MonitorFromWindow(island_hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(island_mon, &mut mi);

        // 1. Check foreground fullscreen on the SAME monitor
        let mut fs = false;
        let fg = GetForegroundWindow();
        if !fg.0.is_null()
            && fg != island_hwnd
            && !aux_hwnds.contains(&fg)
            && fg != GetShellWindow()
            && is_real_app_window(fg)
        {
            if MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST) == island_mon {
                let r = extended_window_rect(fg);
                if r.left <= mi.rcMonitor.left
                    && r.top <= mi.rcMonitor.top
                    && r.right >= mi.rcMonitor.right
                    && r.bottom >= mi.rcMonitor.bottom
                {
                    fs = true;
                }
            }
        }

        // 2. Check any visible app window overlapping island_zone
        struct OverlapCtx {
            island_hwnd: HWND,
            aux: Vec<HWND>,
            zone: RECT,
            shell: HWND,
            hit: bool,
        }
        let mut ctx = OverlapCtx {
            island_hwnd,
            aux: aux_hwnds.to_vec(),
            zone: island_zone,
            shell: GetShellWindow(),
            hit: false,
        };

        unsafe extern "system" fn enum_overlap(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let c = &mut *(lparam.0 as *mut OverlapCtx);
            if hwnd == c.island_hwnd || hwnd == c.shell || c.aux.contains(&hwnd) {
                return BOOL(1);
            }
            if !is_real_app_window(hwnd) {
                return BOOL(1);
            }
            let r = extended_window_rect(hwnd);
            if r.right - r.left < 40 || r.bottom - r.top < 40 {
                return BOOL(1);
            }
            let intersects = r.left < c.zone.right
                && r.right > c.zone.left
                && r.top < c.zone.bottom
                && r.bottom > c.zone.top;
            if intersects {
                c.hit = true;
                return BOOL(0);
            }
            BOOL(1)
        }

        let _ = EnumWindows(Some(enum_overlap), LPARAM(&mut ctx as *mut OverlapCtx as isize));
        (fs, ctx.hit)
    }
}

unsafe fn extended_window_rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        &mut r as *mut _ as *mut _,
        size_of::<RECT>() as u32,
    )
    .is_ok()
    {
        return r;
    }
    let _ = GetWindowRect(hwnd, &mut r);
    r
}

unsafe fn is_real_app_window(hwnd: HWND) -> bool {
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return false;
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TRANSPARENT.0)) != 0 {
        return false;
    }
    let mut cloaked = 0u32;
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut _ as *mut _,
        size_of::<u32>() as u32,
    )
    .is_ok()
        && cloaked != 0
    {
        return false;
    }
    let mut cls_buf = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut cls_buf) as usize;
    let cls = String::from_utf16_lossy(&cls_buf[..n]);
    if matches!(
        cls.as_str(),
        "WorkerW"
            | "Progman"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "XamlExplorerHostIslandWindow"
            | "Windows.UI.Core.CoreWindow"
    ) {
        return false;
    }
    GetWindowTextLengthW(hwnd) > 0
}
