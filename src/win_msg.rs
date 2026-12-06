// Hidden Win32 message host window (titled "Dynamic Island": an identifier, kept across renames) created on the Qt main GUI thread.
// Receives:
// - `WM_COPYDATA` (`DynamicIsland.exe --ipc <cmd> [args]`)
// - `WM_HOTKEY` (Global hotkeys + `WinKeys` bounce hotkey)
// - `WM_CLIPBOARDUPDATE` (`AddClipboardFormatListener`)
// - `WM_POWERBROADCAST` (AC plug/unplug & battery status changes)
// - `WM_DISPLAYCHANGE` (Monitor topology / resolution changes)
// - `WM_APP_WAKE` (Cross-thread wakeup fallback)

use crate::ipc;
use crate::services::winkeys::BOUNCE_HK_ID;
use crate::services::{set_wake_hwnd, AppEvent, EventSink, WM_APP_WAKE};
use std::sync::Mutex;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, RemoveClipboardFormatListener,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WINDOW_EX_STYLE,
    WM_CLIPBOARDUPDATE, WM_COPYDATA, WM_DISPLAYCHANGE, WM_HOTKEY, WM_POWERBROADCAST, WNDCLASSW,
    WS_POPUP,
};

static MSG_SINK: Mutex<Option<EventSink>> = Mutex::new(None);

unsafe extern "system" fn msg_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COPYDATA => {
            if let Some(parts) = ipc::read_copydata(lparam) {
                if let Ok(g) = MSG_SINK.lock() {
                    if let Some(sink) = g.as_ref() {
                        sink.send(AppEvent::Ipc(parts));
                    }
                }
                return LRESULT(1);
            }
        }
        WM_HOTKEY => {
            let id = wparam.0 as i32;
            if let Ok(g) = MSG_SINK.lock() {
                if let Some(sink) = g.as_ref() {
                    if id == BOUNCE_HK_ID || id == BOUNCE_HK_ID + 1 {
                        sink.send(AppEvent::BounceHotkey);
                    } else {
                        sink.send(AppEvent::HotkeyPressed(id));
                    }
                }
            }
            return LRESULT(0);
        }
        WM_CLIPBOARDUPDATE => {
            if let Ok(g) = MSG_SINK.lock() {
                if let Some(sink) = g.as_ref() {
                    sink.send(AppEvent::ClipboardUpdated);
                }
            }
            return LRESULT(0);
        }
        WM_POWERBROADCAST => {
            if let Ok(g) = MSG_SINK.lock() {
                if let Some(sink) = g.as_ref() {
                    sink.send(AppEvent::PowerBroadcast);
                }
            }
            return LRESULT(1);
        }
        WM_DISPLAYCHANGE => {
            if let Ok(g) = MSG_SINK.lock() {
                if let Some(sink) = g.as_ref() {
                    sink.send(AppEvent::DisplayChanged);
                }
            }
            return LRESULT(0);
        }
        m if m == WM_APP_WAKE => {
            crate::qt::wake_main_thread();
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub struct WinMsgHost {
    pub hwnd: HWND,
}

impl WinMsgHost {
    pub fn create(sink: EventSink) -> Self {
        *MSG_SINK.lock().unwrap() = Some(sink);
        unsafe {
            let hinstance = GetModuleHandleW(None).unwrap_or_default();
            let cls_name = w!("DynamicIslandMsgHost");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(msg_wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: cls_name,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            // Top-level invisible window titled "Dynamic Island" so `FindWindowW(None, "Dynamic Island")`
            // from `--ipc` locates it reliably. The title is an identifier, not the app's name: it stays
            // "Dynamic Island" whatever `APP_NAME` says, so older copies and scripts still find this one.
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                cls_name,
                w!("Dynamic Island"),
                WS_POPUP,
                -32000,
                -32000,
                1,
                1,
                None,
                None,
                hinstance,
                None,
            )
            .unwrap_or_default();

            if !hwnd.0.is_null() {
                set_wake_hwnd(hwnd);
                let _ = AddClipboardFormatListener(hwnd);
            }
            Self { hwnd }
        }
    }
}

impl Drop for WinMsgHost {
    fn drop(&mut self) {
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = RemoveClipboardFormatListener(self.hwnd);
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
