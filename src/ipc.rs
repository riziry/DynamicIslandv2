// WM_COPYDATA (0x004A) IPC for `DynamicIsland.exe --ipc <cmd> [args]` (same wire format as v1).
use std::ffi::c_void;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, SendMessageW, WM_COPYDATA,
};

pub const IPC_MAGIC: usize = 0x4449; // 'DI'

pub fn send(parts: &[String]) -> bool {
    unsafe {
        let hwnd: HWND = match FindWindowW(w!("DynamicIslandMsgHost"), w!("Dynamic Island")) {
            Ok(h) if !h.0.is_null() => h,
            _ => match FindWindowW(None, w!("Dynamic Island")) {
                Ok(h) if !h.0.is_null() => h,
                _ => return false,
            },
        };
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
            dwData: IPC_MAGIC,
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
