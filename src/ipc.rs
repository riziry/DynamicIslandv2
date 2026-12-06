// WM_COPYDATA (0x004A) IPC for `FluxIsland.exe --ipc <cmd> [args]`: the parts joined by U+001F, in a
// COPYDATASTRUCT tagged `IPC_MAGIC`, sent to the hidden message window (class `MSG_CLASS`, see win_msg.rs).
use std::ffi::c_void;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, SendMessageW, WM_COPYDATA,
};

pub const IPC_MAGIC: usize = 0x4649; // 'FI'
pub const MSG_CLASS: PCWSTR = w!("FluxIslandMsgHost");
/// The message window's title. The visible windows carry the same name, so look it up by class.
pub const MSG_TITLE: PCWSTR = w!("Flux Island");

/// What islands from before the rename listen on (Dynamic Island v1, and v2 up to 2.6.0): `send`
/// falls back to it, so the setup can ask a running old island to quit before it moves the install.
const LEGACY_MAGIC: usize = 0x4449; // 'DI'
const LEGACY_CLASS: PCWSTR = w!("DynamicIslandMsgHost");
const LEGACY_TITLE: PCWSTR = w!("Dynamic Island");

fn find_target() -> Option<(HWND, usize)> {
    let found = |h: windows::core::Result<HWND>| h.ok().filter(|h| !h.0.is_null());
    unsafe {
        if let Some(h) = found(FindWindowW(MSG_CLASS, MSG_TITLE)) {
            return Some((h, IPC_MAGIC));
        }
        // v2 before the rename, then v1 (another class, same title)
        found(FindWindowW(LEGACY_CLASS, LEGACY_TITLE))
            .or_else(|| found(FindWindowW(None, LEGACY_TITLE)))
            .map(|h| (h, LEGACY_MAGIC))
    }
}

pub fn send(parts: &[String]) -> bool {
    let Some((hwnd, magic)) = find_target() else {
        return false;
    };
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != 0 {
            let _ = AllowSetForegroundWindow(pid);
        }
        let payload = parts.join("\u{001f}");
        let mut bytes = payload.into_bytes();
        if bytes.is_empty() {
            bytes.push(0);
        }
        let cds = COPYDATASTRUCT {
            dwData: magic,
            cbData: bytes.len() as u32,
            lpData: bytes.as_mut_ptr() as *mut c_void,
        };
        SendMessageW(
            hwnd,
            WM_COPYDATA,
            WPARAM(0),
            LPARAM(&cds as *const COPYDATASTRUCT as isize),
        );
        true
    }
}

pub unsafe fn read_copydata(lparam: LPARAM) -> Option<Vec<String>> {
    if lparam.0 == 0 {
        return None;
    }
    let cds = &*(lparam.0 as *const COPYDATASTRUCT);
    if cds.dwData != IPC_MAGIC || cds.cbData == 0 || cds.lpData.is_null() {
        return None;
    }
    let slice = std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize);
    let text = String::from_utf8_lossy(slice);
    let trimmed = text.trim_end_matches('\0');
    Some(trimmed.split('\u{001f}').map(|s| s.to_string()).collect())
}
