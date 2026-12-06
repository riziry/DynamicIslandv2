// Linux/Hyprland-style Win+... shortcuts via WH_KEYBOARD_LL + Bounce Hotkey + Virtual Desktops.
use crate::services::{AppEvent, EventSink};
use crate::store::AppSettings;
use std::ffi::c_void;
use std::mem::size_of;
use std::process::Command;
use std::sync::Mutex;
use std::time::Instant;
use windows::core::{w, GUID, HRESULT, IUnknown, Interface};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, IServiceProvider, CLSCTX_ALL};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, SendInput, UnregisterHotKey, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
    VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetAncestor, GetClassNameW, GetForegroundWindow, PostMessageW,
    SetForegroundWindow, SetWindowsHookExW, UnhookWindowsHookEx, GA_ROOT, HHOOK, KBDLLHOOKSTRUCT,
    SC_CLOSE, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSCOMMAND, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

pub const BOUNCE_HK_ID: i32 = 0x4F00;
const EXTRA_TAG: usize = 0x4649_574B; // "FIWK"
const VK_MASK: u16 = 0xE8;

struct HookState {
    sink: Option<EventSink>,
    phys: [bool; 256],
    swallowed: [bool; 256],
    hk_ok: bool,
    hk_vk: u16,
    pending: Option<String>,
}

static STATE: Mutex<HookState> = Mutex::new(HookState {
    sink: None,
    phys: [false; 256],
    swallowed: [false; 256],
    hk_ok: false,
    hk_vk: 0,
    pending: None,
});

unsafe extern "system" fn kb_ll_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && lparam.0 != 0 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        // Ignore injected keys
        if (kb.flags.0 & 0x10) != 0 || kb.dwExtraInfo == EXTRA_TAG {
            return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
        }
        let vk = kb.vkCode as usize;
        let msg = wparam.0 as u32;
        let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

        if let Ok(mut st) = STATE.lock() {
            if vk < 256 {
                st.phys[vk] = down;
            }
            if up && vk < 256 && st.swallowed[vk] {
                st.swallowed[vk] = false;
                return LRESULT(1);
            }
            if !down {
                return CallNextHookEx(HHOOK::default(), code, wparam, lparam);
            }
            if vk < 256 && st.swallowed[vk] {
                return LRESULT(1);
            }

            let is_down = |k: usize, phys: &[bool; 256]| -> bool {
                phys[k] && ((GetAsyncKeyState(k as i32) as u16) & 0x8000) != 0
            };

            let win = is_down(0x5B, &st.phys) || is_down(0x5C, &st.phys);
            let shift = is_down(0xA0, &st.phys) || is_down(0xA1, &st.phys);
            let ctrl = is_down(0xA2, &st.phys) || is_down(0xA3, &st.phys);
            let alt = is_down(0xA4, &st.phys) || is_down(0xA5, &st.phys);

            if win && !ctrl && !alt {
                let base_act = match kb.vkCode {
                    0x31..=0x39 => Some(format!("desk{}", kb.vkCode - 0x30)),
                    0x30 => Some("desk10".to_string()),
                    0x0D => Some("terminal".to_string()),
                    0x46 => Some("files".to_string()),
                    0x42 => Some("browser".to_string()),
                    0x51 => Some("close".to_string()),
                    0x20 | 0xBF => Some("launcher".to_string()),
                    _ => None,
                };
                let act = match (base_act, shift) {
                    (Some(a), true) if a.starts_with("desk") => {
                        Some(a.replacen("desk", "move", 1))
                    }
                    (_, true) => None,
                    (a, false) => a,
                };

                if let Some(action) = act {
                    if vk < 256 {
                        st.swallowed[vk] = true;
                    }
                    if st.hk_ok {
                        let hk_vk = st.hk_vk;
                        st.pending = Some(action);
                        drop(st);
                        inject_tap(hk_vk);
                    } else {
                        let sink = st.sink.clone();
                        drop(st);
                        inject_tap(VK_MASK);
                        if let Some(s) = sink {
                            s.send(AppEvent::WinKeyAction(action));
                        }
                    }
                    return LRESULT(1);
                }
            }
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

unsafe fn inject_tap(vk: u16) {
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: Default::default(),
                    time: 0,
                    dwExtraInfo: EXTRA_TAG,
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: EXTRA_TAG,
                },
            },
        },
    ];
    let _ = SendInput(&inputs, size_of::<INPUT>() as i32);
}

pub struct WinKeysManager {
    hook: Option<HHOOK>,
    vdesk: VDeskCache,
}

impl WinKeysManager {
    pub fn new(sink: EventSink) -> Self {
        STATE.lock().unwrap().sink = Some(sink);
        Self {
            hook: None,
            vdesk: VDeskCache::new(),
        }
    }

    pub fn apply(&mut self, hwnd: HWND, enabled: bool) {
        unsafe {
            if let Some(h) = self.hook.take() {
                let _ = UnhookWindowsHookEx(h);
            }
            let _ = UnregisterHotKey(hwnd, BOUNCE_HK_ID);
            let _ = UnregisterHotKey(hwnd, BOUNCE_HK_ID + 1);
            {
                let mut st = STATE.lock().unwrap();
                st.hk_ok = false;
                st.hk_vk = 0;
                st.swallowed = [false; 256];
                st.pending = None;
            }
            if !enabled {
                return;
            }

            let candidates: Vec<u16> = [
                0x97, 0x98, 0x99, 0x9A, 0x9B, 0x9C, 0x9D, 0x9E, 0x9F, 0x88, 0x89, 0x8A, 0x8B,
            ]
            .into_iter()
            .chain((0x7Cu16..=0x87u16).rev())
            .collect();

            let mut chosen = None;
            for vk in candidates {
                let ok1 =
                    RegisterHotKey(hwnd, BOUNCE_HK_ID, MOD_WIN | MOD_NOREPEAT, vk as u32).is_ok();
                let ok2 = ok1
                    && RegisterHotKey(
                        hwnd,
                        BOUNCE_HK_ID + 1,
                        MOD_WIN | MOD_SHIFT | MOD_NOREPEAT,
                        vk as u32,
                    )
                    .is_ok();
                if ok2 {
                    chosen = Some(vk);
                    break;
                }
                if ok1 {
                    let _ = UnregisterHotKey(hwnd, BOUNCE_HK_ID);
                }
            }

            if let Some(vk) = chosen {
                let mut st = STATE.lock().unwrap();
                st.hk_ok = true;
                st.hk_vk = vk;
            }

            let hmod = GetModuleHandleW(None).unwrap_or_default();
            if let Ok(h) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_ll_proc), hmod, 0) {
                self.hook = Some(h);
            }
        }
    }

    pub fn take_bounce_pending(&self) -> Option<String> {
        STATE.lock().unwrap().pending.take()
    }

    pub fn execute(&mut self, action: &str, island_hwnd: HWND, s: &AppSettings) -> bool {
        if action == "launcher" {
            return true; // Caller opens launcher
        }
        if action == "close" {
            if let Some(fg) = target_window(island_hwnd) {
                unsafe {
                    let _ = PostMessageW(fg, WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
                }
            }
            return false;
        }
        if action == "terminal" {
            let cmd = if s.win_terminal.trim().is_empty() {
                "wt.exe"
            } else {
                s.win_terminal.trim()
            };
            if spawn_shell(cmd).is_err() {
                let _ = spawn_shell("powershell.exe");
            }
            return false;
        }
        if action == "files" {
            let cmd = if s.win_files.trim().is_empty() {
                "explorer.exe"
            } else {
                s.win_files.trim()
            };
            let _ = spawn_shell(cmd);
            return false;
        }
        if action == "browser" {
            let cmd = if s.win_browser.trim().is_empty() {
                "https://"
            } else {
                s.win_browser.trim()
            };
            let _ = Command::new("cmd.exe").args(["/c", "start", "", cmd]).spawn();
            return false;
        }
        if let Some(num_s) = action.strip_prefix("desk") {
            if let Ok(n) = num_s.parse::<usize>() {
                let idx = n.saturating_sub(1);
                if !com_switch_desktop(idx) {
                    self.vdesk.fallback_switch(idx);
                }
            }
            return false;
        }
        if let Some(num_s) = action.strip_prefix("move") {
            if let Ok(n) = num_s.parse::<usize>() {
                let idx = n.saturating_sub(1);
                if let Some(fg) = target_window(island_hwnd) {
                    if com_move_to_desktop(fg, idx, s.win_move_follow) {
                        if s.win_move_follow {
                            unsafe {
                                let _ = SetForegroundWindow(fg);
                            }
                        }
                    } else if s.win_move_follow {
                        self.vdesk.fallback_switch(idx);
                    }
                }
            }
            return false;
        }
        false
    }
}

fn spawn_shell(cmd: &str) -> std::io::Result<std::process::Child> {
    let mut parts = cmd.split_whitespace();
    let exe = parts.next().unwrap_or(cmd);
    let args: Vec<&str> = parts.collect();
    Command::new(exe).args(&args).spawn()
}

fn target_window(island_hwnd: HWND) -> Option<HWND> {
    unsafe {
        let mut fg = GetForegroundWindow();
        if fg.0.is_null() {
            return None;
        }
        let root = GetAncestor(fg, GA_ROOT);
        if !root.0.is_null() {
            fg = root;
        }
        if fg == island_hwnd {
            return None;
        }
        let mut cls_buf = [0u16; 64];
        let len = GetClassNameW(fg, &mut cls_buf) as usize;
        let cls = String::from_utf16_lossy(&cls_buf[..len]);
        if matches!(
            cls.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return None;
        }
        Some(fg)
    }
}

// ============================================================================
// Virtual Desktop Switching: Win11 24H2+ ImmersiveShell COM + Registry/Keystroke Fallback
// ============================================================================

const CLSID_IMMERSIVE_SHELL: GUID = GUID::from_u128(0xC2F03A33_21F5_47FA_B4BB_156362A2F239);
const CLSID_VD_MGR_INTERNAL: GUID = GUID::from_u128(0xC5E0CDCA_7B6E_41B2_9FC4_D93975CC467B);
const IID_VD_MGR_INTERNAL_24H2: GUID = GUID::from_u128(0x53F5CA0B_158F_4124_900C_057158060B27);
const IID_APP_VIEW_COLLECTION: GUID = GUID::from_u128(0x1841C6D7_4F9D_42C0_AF41_8747538F10E5);
const IID_OBJECT_ARRAY: GUID = GUID::from_u128(0x92CA9DCD_5622_4BBA_A805_5E9F541BD8C9);
const IID_VIRTUAL_DESKTOP: GUID = GUID::from_u128(0x3F07F4BE_B107_441A_AF0F_39D82529072C);

#[repr(C)]
struct IObjectArrayVtbl {
    base: windows::core::IUnknown_Vtbl,
    get_count: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT,
    get_at: unsafe extern "system" fn(*mut c_void, u32, *const GUID, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct IVDManagerInternalVtbl {
    base: windows::core::IUnknown_Vtbl,
    get_count: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
    move_view_to_desktop: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT,
    can_view_move: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut i32) -> HRESULT,
    get_current_desktop: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    get_desktops: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    get_adjacent: unsafe extern "system" fn(*mut c_void, *mut c_void, i32, *mut *mut c_void) -> HRESULT,
    switch_desktop: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    switch_and_move: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    create_desktop: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    move_desktop: unsafe extern "system" fn(*mut c_void, *mut c_void, i32) -> HRESULT,
    remove_desktop: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT,
    find_desktop: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    get_switch_include_exclude:
        unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void, *mut *mut c_void) -> HRESULT,
    set_desktop_name: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT,
    set_desktop_wallpaper: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT,
    update_wallpaper_all: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
}

unsafe fn vd_manager() -> Option<IUnknown> {
    let sp = CoCreateInstance::<_, IServiceProvider>(&CLSID_IMMERSIVE_SHELL, None, CLSCTX_ALL).ok()?;
    let mut mgr_ptr: *mut c_void = std::ptr::null_mut();
    if (Interface::vtable(&sp).QueryService)(
        Interface::as_raw(&sp),
        &CLSID_VD_MGR_INTERNAL,
        &IID_VD_MGR_INTERNAL_24H2,
        &mut mgr_ptr,
    )
    .is_err()
        || mgr_ptr.is_null()
    {
        return None;
    }
    Some(IUnknown::from_raw(mgr_ptr))
}

/// Windows 11 keeps a separate wallpaper per virtual desktop, and SPI_SETDESKWALLPAPER only
/// touches the current one. Push the path to every desktop: the internal shell API first
/// (live, 24H2+), then the per-desktop registry values as a fallback for other builds.
/// The calling thread must have COM initialised.
pub fn set_wallpaper_all_desktops(path: &str) {
    let com_ok = unsafe {
        match vd_manager() {
            Some(mgr) => {
                let h = windows::core::HSTRING::from(path);
                let raw_h: *mut c_void = std::mem::transmute_copy(&h);
                let vtbl = &**(mgr.as_raw() as *const *const IVDManagerInternalVtbl);
                (vtbl.update_wallpaper_all)(mgr.as_raw(), raw_h).is_ok()
            }
            None => false,
        }
    };
    if !com_ok {
        write_registry_desktop_wallpapers(path);
    }
}

fn write_registry_desktop_wallpapers(path: &str) {
    use windows::Win32::System::Registry::{RegCreateKeyExW, RegSetValueExW, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ};
    let (_, count) = read_registry_vdesks();
    let ids = read_registry_vdesk_ids();
    let val: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    for id in ids.iter().take(count) {
        let key = format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops\\Desktops\\{}",
            guid_braced(id)
        );
        let key_w: Vec<u16> = key.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let mut hkey = HKEY::default();
            if RegCreateKeyExW(
                HKEY_CURRENT_USER,
                windows::core::PCWSTR(key_w.as_ptr()),
                0,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut hkey,
                None,
            )
            .is_ok()
            {
                let _ = RegSetValueExW(
                    hkey,
                    w!("Wallpaper"),
                    0,
                    REG_SZ,
                    Some(std::slice::from_raw_parts(val.as_ptr() as *const u8, val.len() * 2)),
                );
                let _ = RegCloseKey(hkey);
            }
        }
    }
}

fn guid_braced(b: &[u8; 16]) -> String {
    let d1 = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let d2 = u16::from_le_bytes([b[4], b[5]]);
    let d3 = u16::from_le_bytes([b[6], b[7]]);
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        d1, d2, d3, b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

fn read_registry_vdesk_ids() -> Vec<[u8; 16]> {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops"),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return Vec::new();
        }
        let mut ids = vec![0u8; 16 * 64];
        let mut len = ids.len() as u32;
        let ok = RegQueryValueExW(hkey, w!("VirtualDesktopIDs"), None, None, Some(ids.as_mut_ptr()), Some(&mut len)).is_ok();
        let _ = RegCloseKey(hkey);
        if !ok {
            return Vec::new();
        }
        ids[..len as usize]
            .chunks_exact(16)
            .map(|c| {
                let mut a = [0u8; 16];
                a.copy_from_slice(c);
                a
            })
            .collect()
    }
}

#[repr(C)]
struct IAppViewCollectionVtbl {
    base: windows::core::IUnknown_Vtbl,
    get_views: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    get_views_by_zorder: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    get_views_by_aumid: unsafe extern "system" fn(*mut c_void, *const u16, *mut *mut c_void) -> HRESULT,
    get_view_for_hwnd: unsafe extern "system" fn(*mut c_void, HWND, *mut *mut c_void) -> HRESULT,
}

unsafe fn get_or_create_desktop(mgr_unk: &IUnknown, index: usize) -> Option<IUnknown> {
    let raw = mgr_unk.as_raw();
    let vtbl = &**(raw as *const *const IVDManagerInternalVtbl);
    let mut count = 0i32;
    if (vtbl.get_count)(raw, &mut count).is_err() {
        return None;
    }
    while (count as usize) <= index && count < 20 {
        let mut created: *mut c_void = std::ptr::null_mut();
        if (vtbl.create_desktop)(raw, &mut created).is_err() || created.is_null() {
            break;
        }
        let _ = IUnknown::from_raw(created);
        count += 1;
    }
    let mut arr_ptr: *mut c_void = std::ptr::null_mut();
    if (vtbl.get_desktops)(raw, &mut arr_ptr).is_err() || arr_ptr.is_null() {
        return None;
    }
    let arr_unk = IUnknown::from_raw(arr_ptr);
    let arr_vtbl = &**(arr_unk.as_raw() as *const *const IObjectArrayVtbl);
    let mut desk_ptr: *mut c_void = std::ptr::null_mut();
    let hr = (arr_vtbl.get_at)(
        arr_unk.as_raw(),
        index as u32,
        &IID_VIRTUAL_DESKTOP,
        &mut desk_ptr,
    );
    let _ = IID_OBJECT_ARRAY;
    if hr.is_ok() && !desk_ptr.is_null() {
        Some(IUnknown::from_raw(desk_ptr))
    } else {
        None
    }
}

fn com_switch_desktop(index: usize) -> bool {
    unsafe {
        let Ok(sp) = CoCreateInstance::<_, IServiceProvider>(&CLSID_IMMERSIVE_SHELL, None, CLSCTX_ALL)
        else {
            return false;
        };
        let mut mgr_ptr: *mut c_void = std::ptr::null_mut();
        if (Interface::vtable(&sp).QueryService)(
            Interface::as_raw(&sp),
            &CLSID_VD_MGR_INTERNAL,
            &IID_VD_MGR_INTERNAL_24H2,
            &mut mgr_ptr,
        )
        .is_err()
            || mgr_ptr.is_null()
        {
            return false;
        }
        let mgr_unk = IUnknown::from_raw(mgr_ptr);
        let Some(desk) = get_or_create_desktop(&mgr_unk, index) else {
            return false;
        };
        let vtbl = &**(mgr_unk.as_raw() as *const *const IVDManagerInternalVtbl);
        (vtbl.switch_desktop)(mgr_unk.as_raw(), desk.as_raw()).is_ok()
    }
}

fn com_move_to_desktop(hwnd: HWND, index: usize, follow: bool) -> bool {
    unsafe {
        let Ok(sp) = CoCreateInstance::<_, IServiceProvider>(&CLSID_IMMERSIVE_SHELL, None, CLSCTX_ALL)
        else {
            return false;
        };
        let mut mgr_ptr: *mut c_void = std::ptr::null_mut();
        if (Interface::vtable(&sp).QueryService)(
            Interface::as_raw(&sp),
            &CLSID_VD_MGR_INTERNAL,
            &IID_VD_MGR_INTERNAL_24H2,
            &mut mgr_ptr,
        )
        .is_err()
            || mgr_ptr.is_null()
        {
            return false;
        }
        let mgr_unk = IUnknown::from_raw(mgr_ptr);

        let mut views_ptr: *mut c_void = std::ptr::null_mut();
        if (Interface::vtable(&sp).QueryService)(
            Interface::as_raw(&sp),
            &IID_APP_VIEW_COLLECTION,
            &IID_APP_VIEW_COLLECTION,
            &mut views_ptr,
        )
        .is_err()
            || views_ptr.is_null()
        {
            return false;
        }
        let views_unk = IUnknown::from_raw(views_ptr);
        let views_vtbl = &**(views_unk.as_raw() as *const *const IAppViewCollectionVtbl);
        let mut view_ptr: *mut c_void = std::ptr::null_mut();
        if (views_vtbl.get_view_for_hwnd)(views_unk.as_raw(), hwnd, &mut view_ptr).is_err()
            || view_ptr.is_null()
        {
            return false;
        }
        let view_unk = IUnknown::from_raw(view_ptr);
        let Some(desk) = get_or_create_desktop(&mgr_unk, index) else {
            return false;
        };
        let mgr_vtbl = &**(mgr_unk.as_raw() as *const *const IVDManagerInternalVtbl);
        let ok = (mgr_vtbl.move_view_to_desktop)(mgr_unk.as_raw(), view_unk.as_raw(), desk.as_raw())
            .is_ok();
        if ok && follow {
            let _ = (mgr_vtbl.switch_desktop)(mgr_unk.as_raw(), desk.as_raw());
        }
        ok
    }
}

struct VDeskCache {
    last_at: Option<Instant>,
    last_target: usize,
    last_count: usize,
}

impl VDeskCache {
    fn new() -> Self {
        Self {
            last_at: None,
            last_target: 0,
            last_count: 1,
        }
    }

    fn fallback_switch(&mut self, target: usize) {
        let (reg_cur, reg_count) = read_registry_vdesks();
        let (cur, mut count) = if self
            .last_at
            .map(|t| t.elapsed().as_millis() < 900)
            .unwrap_or(false)
        {
            (self.last_target, reg_count.max(self.last_count))
        } else {
            (reg_cur, reg_count)
        };
        if target == cur && target < count {
            return;
        }
        unsafe {
            let win_held = ((GetAsyncKeyState(0x5B) as u16) & 0x8000) != 0
                || ((GetAsyncKeyState(0x5C) as u16) & 0x8000) != 0;
            let mut seq: Vec<INPUT> = Vec::new();
            let push_key = |seq: &mut Vec<INPUT>, vk: u16, up: bool, ext: bool| {
                let mut flags = Default::default();
                if up {
                    flags |= KEYEVENTF_KEYUP;
                }
                if ext {
                    flags |= KEYEVENTF_EXTENDEDKEY;
                }
                seq.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VIRTUAL_KEY(vk),
                            wScan: 0,
                            dwFlags: flags,
                            time: 0,
                            dwExtraInfo: EXTRA_TAG,
                        },
                    },
                });
            };

            if !win_held {
                push_key(&mut seq, 0x5B, false, false);
            }
            push_key(&mut seq, 0xA2, false, false); // LCtrl down
            if target >= count {
                while count <= target && count < 12 {
                    push_key(&mut seq, 0x44, false, false); // 'D'
                    push_key(&mut seq, 0x44, true, false);
                    count += 1;
                }
            } else if target > cur {
                for _ in 0..(target - cur) {
                    push_key(&mut seq, 0x27, false, true); // Right
                    push_key(&mut seq, 0x27, true, true);
                }
            } else {
                for _ in 0..(cur - target) {
                    push_key(&mut seq, 0x25, false, true); // Left
                    push_key(&mut seq, 0x25, true, true);
                }
            }
            push_key(&mut seq, 0xA2, true, false); // LCtrl up
            push_key(&mut seq, VK_MASK, false, false);
            push_key(&mut seq, VK_MASK, true, false);
            if !win_held {
                push_key(&mut seq, 0x5B, true, false);
            }
            let _ = SendInput(&seq, size_of::<INPUT>() as i32);
        }
        self.last_at = Some(Instant::now());
        self.last_target = target;
        self.last_count = count;
    }
}

fn read_registry_vdesks() -> (usize, usize) {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops"),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return (0, 1);
        }
        let mut ids = vec![0u8; 320];
        let mut ids_len = ids.len() as u32;
        let has_ids = RegQueryValueExW(
            hkey,
            w!("VirtualDesktopIDs"),
            None,
            None,
            Some(ids.as_mut_ptr()),
            Some(&mut ids_len),
        )
        .is_ok();
        let count = if has_ids && ids_len >= 16 {
            (ids_len as usize) / 16
        } else {
            1
        };

        let mut cur_guid = [0u8; 16];
        let mut cur_len = 16u32;
        let has_cur = RegQueryValueExW(
            hkey,
            w!("CurrentVirtualDesktop"),
            None,
            None,
            Some(cur_guid.as_mut_ptr()),
            Some(&mut cur_len),
        )
        .is_ok()
            && cur_len == 16;
        let _ = RegCloseKey(hkey);

        let mut cur_idx = 0usize;
        if has_ids && has_cur {
            for i in 0..count {
                if ids[i * 16..(i + 1) * 16] == cur_guid {
                    cur_idx = i;
                    break;
                }
            }
        }
        (cur_idx, count.max(1))
    }
}
