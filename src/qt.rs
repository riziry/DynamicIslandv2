// Safe Rust wrapper over the Qt 6 C++ QML bridge (`cpp/qt_bridge.h` / `flux_qt_bridge.dll`)
// loaded dynamically at runtime so `--ipc` / `--uninstall` start instantaneously and dev
// builds run seamlessly from either the repo root or `target/{debug,release}`.

use crate::app_info::log_write;
use crate::gfx::BgraImage;
use crate::store::to_wide_str;
use serde_json::Value;
use std::collections::HashMap;
use std::env;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::slice;
use std::sync::{Arc, Mutex, OnceLock};
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW, SetDllDirectoryW};

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliceId {
    Theme = 0,
    Settings = 1,
    Island = 2,
    ActiveEvent = 3,
    Media = 4,
    Timer = 5,
    Todos = 6,
    Shelf = 7,
    Stats = 8,
    Ai = 9,
    Games = 10,
    Launcher = 11,
    Wallpapers = 12,
    Windows = 13,
    Lyrics = 14,
}

type FluxImageWriteFn = unsafe extern "C" fn(
    ctx: *mut c_void,
    w: u32,
    h: u32,
    bgra_premul: *const u8,
);

#[repr(C)]
pub struct FluxRustCallbacks {
    pub on_ready: unsafe extern "C" fn(user_data: *mut c_void),
    pub on_tick: unsafe extern "C" fn(user_data: *mut c_void),
    pub on_action: unsafe extern "C" fn(
        user_data: *mut c_void,
        action: *const u8,
        action_len: usize,
        payload_json: *const u8,
        payload_len: usize,
    ),
    pub on_island_hwnd: unsafe extern "C" fn(user_data: *mut c_void, hwnd: *mut c_void),
    pub on_aux_hwnd: unsafe extern "C" fn(
        user_data: *mut c_void,
        kind: *const u8,
        kind_len: usize,
        hwnd: *mut c_void,
    ),
    pub on_get_image: unsafe extern "C" fn(
        user_data: *mut c_void,
        id: *const u8,
        id_len: usize,
        img_ctx: *mut c_void,
        writer: FluxImageWriteFn,
    ) -> bool,
    pub user_data: *mut c_void,
}

struct BridgeApi {
    _module: HMODULE,
    run: unsafe extern "C" fn(cb: *const FluxRustCallbacks, renderer_mode: i32) -> i32,
    set_slice: unsafe extern "C" fn(slice_id: i32, json_utf8: *const u8, json_len: usize),
    emit_party: unsafe extern "C" fn(seed: i32),
    emit_mini_ping: unsafe extern "C" fn(color_utf8: *const u8, len: usize),
    emit_shake: unsafe extern "C" fn(),
    emit_focus: unsafe extern "C" fn(target_utf8: *const u8, len: usize),
    emit_settings_search: unsafe extern "C" fn(query_utf8: *const u8, len: usize),
    snap: unsafe extern "C" fn(dir_utf8: *const u8, dir_len: usize, prefix_utf8: *const u8, prefix_len: usize),
    record: unsafe extern "C" fn(dir_utf8: *const u8, dir_len: usize, seconds: f64),
    sync_tray: unsafe extern "C" fn(dnd_on: bool, caffeine_on: bool),
    set_fast_tick: unsafe extern "C" fn(fast_16ms: bool),
    set_tick_ms: unsafe extern "C" fn(ms: i32),
    wake: unsafe extern "C" fn(),
    quit: unsafe extern "C" fn(),
    post_viz: unsafe extern "C" fn(levels: *const f32, n: usize, live: bool),
}

unsafe impl Send for BridgeApi {}
unsafe impl Sync for BridgeApi {}

static BRIDGE: OnceLock<BridgeApi> = OnceLock::new();

fn resolve_runtime_dir() -> PathBuf {
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));

    let candidates = [
        exe_dir.clone(),
        exe_dir.join("target").join("release"),
        exe_dir.join("target").join("debug"),
    ];
    for c in &candidates {
        if c.join("flux_qt_bridge.dll").is_file() && c.join("Qt6Core.dll").is_file() {
            return c.clone();
        }
    }
    for c in &candidates {
        if c.join("flux_qt_bridge.dll").is_file() {
            return c.clone();
        }
    }
    exe_dir
}

fn configure_qt_paths(rt_dir: &Path) {
    let wide_dir = to_wide_str(&rt_dir.to_string_lossy());
    unsafe {
        let _ = SetDllDirectoryW(PCWSTR(wide_dir.as_ptr()));
    }
    if env::var_os("QT_PLUGIN_PATH").is_none() && rt_dir.join("platforms").is_dir() {
        env::set_var("QT_PLUGIN_PATH", rt_dir);
    }
    let qml_mods = rt_dir.join("qml");
    if qml_mods.join("QtQuick").is_dir() {
        if env::var_os("QML_IMPORT_PATH").is_none() {
            env::set_var("QML_IMPORT_PATH", &qml_mods);
        }
        if env::var_os("QML2_IMPORT_PATH").is_none() {
            env::set_var("QML2_IMPORT_PATH", &qml_mods);
        }
    }
}

unsafe fn load_sym<T: Copy>(h: HMODULE, name: &[u8]) -> Result<T, String> {
    let proc = GetProcAddress(h, PCSTR(name.as_ptr())).ok_or_else(|| {
        format!(
            "missing symbol {} in flux_qt_bridge.dll",
            String::from_utf8_lossy(&name[..name.len().saturating_sub(1)])
        )
    })?;
    Ok(std::mem::transmute_copy(&proc))
}

fn ensure_bridge() -> Result<&'static BridgeApi, String> {
    if let Some(api) = BRIDGE.get() {
        return Ok(api);
    }
    let rt_dir = resolve_runtime_dir();
    configure_qt_paths(&rt_dir);

    let dll_path = rt_dir.join("flux_qt_bridge.dll");
    let wide_dll = to_wide_str(&dll_path.to_string_lossy());
    let h = unsafe {
        LoadLibraryW(PCWSTR(wide_dll.as_ptr()))
            .or_else(|_| {
                let fallback = to_wide_str("flux_qt_bridge.dll");
                LoadLibraryW(PCWSTR(fallback.as_ptr()))
            })
            .map_err(|e| format!("LoadLibraryW({}): {}", dll_path.display(), e))?
    };

    // A bridge from another build (an update that replaced only the exe, a stale exe next to a
    // fresh target\release) can lack exports or read the slices differently: stop here, and say so.
    let built = unsafe {
        GetProcAddress(h, PCSTR(b"flux_qt_build_id\0".as_ptr())).map(|f| {
            let f: unsafe extern "C" fn() -> *const std::ffi::c_char = std::mem::transmute(f);
            std::ffi::CStr::from_ptr(f()).to_string_lossy().into_owned()
        })
    };
    if built.as_deref() != Some(env!("FLUX_BRIDGE_ID")) {
        return Err(format!(
            "{} is from another build (bridge {}, app {})",
            dll_path.display(),
            built.as_deref().unwrap_or("older than 2.7"),
            env!("FLUX_BRIDGE_ID")
        ));
    }

    let api = unsafe {
        BridgeApi {
            _module: h,
            run: load_sym(h, b"flux_qt_run\0")?,
            set_slice: load_sym(h, b"flux_qt_set_slice\0")?,
            emit_party: load_sym(h, b"flux_qt_emit_party\0")?,
            emit_mini_ping: load_sym(h, b"flux_qt_emit_mini_ping\0")?,
            emit_shake: load_sym(h, b"flux_qt_emit_shake\0")?,
            emit_focus: load_sym(h, b"flux_qt_emit_focus\0")?,
            emit_settings_search: load_sym(h, b"flux_qt_emit_settings_search\0")?,
            snap: load_sym(h, b"flux_qt_snap\0")?,
            record: load_sym(h, b"flux_qt_record\0")?,
            sync_tray: load_sym(h, b"flux_qt_sync_tray\0")?,
            set_fast_tick: load_sym(h, b"flux_qt_set_fast_tick\0")?,
            set_tick_ms: load_sym(h, b"flux_qt_set_tick_ms\0")?,
            wake: load_sym(h, b"flux_qt_wake\0")?,
            quit: load_sym(h, b"flux_qt_quit\0")?,
            post_viz: load_sym(h, b"flux_qt_post_viz\0")?,
        }
    };
    let _ = BRIDGE.set(api);
    Ok(BRIDGE.get().unwrap())
}

// ============================================================================
// Global Image Store for `image://flux/<key>`
// ============================================================================

fn image_map() -> &'static Mutex<HashMap<String, Arc<BgraImage>>> {
    static MAP: OnceLock<Mutex<HashMap<String, Arc<BgraImage>>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn set_image(key: impl Into<String>, img: Arc<BgraImage>) {
    if let Ok(mut g) = image_map().lock() {
        g.insert(key.into(), img);
    }
}

pub fn remove_images_with_prefix(prefix: &str) {
    if let Ok(mut g) = image_map().lock() {
        g.retain(|k, _| !k.starts_with(prefix));
    }
}

pub fn has_image(key: &str) -> bool {
    image_map()
        .lock()
        .map(|g| g.contains_key(key))
        .unwrap_or(false)
}

unsafe extern "C" fn cb_get_image(
    _user_data: *mut c_void,
    id: *const u8,
    id_len: usize,
    img_ctx: *mut c_void,
    writer: FluxImageWriteFn,
) -> bool {
    if id.is_null() || id_len == 0 {
        return false;
    }
    let key = String::from_utf8_lossy(slice::from_raw_parts(id, id_len));
    let found = image_map()
        .lock()
        .ok()
        .and_then(|g| g.get(key.as_ref()).cloned());
    if let Some(img) = found {
        if img.width > 0
            && img.height > 0
            && img.data.len() >= (img.width as usize * img.height as usize * 4)
        {
            writer(img_ctx, img.width, img.height, img.data.as_ptr());
            return true;
        }
    }
    false
}

// ============================================================================
// Safe Bridge Helper Functions
// ============================================================================

// Tests capture what would go to QML (see controller::sim_dump): the last value of each slice,
// and (`TRACE`) every slice and signal in the order they were sent, for before / after checks of
// refactors (controller::scenario).
#[cfg(test)]
thread_local! {
    pub static CAPTURED_SLICES: std::cell::RefCell<HashMap<i32, Value>> = std::cell::RefCell::new(HashMap::new());
    pub static TRACE: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new());
}

#[cfg(test)]
fn trace(line: String) {
    TRACE.with(|t| t.borrow_mut().push(line));
}

pub fn set_slice(slice: SliceId, val: &Value) {
    #[cfg(test)]
    CAPTURED_SLICES.with(|c| {
        c.borrow_mut().insert(slice as i32, val.clone());
    });
    #[cfg(test)]
    trace(format!("slice {} {}", slice as i32, val));
    if let Some(api) = BRIDGE.get() {
        if let Ok(s) = serde_json::to_string(val) {
            unsafe {
                (api.set_slice)(slice as i32, s.as_ptr(), s.len());
            }
        }
    }
}

pub fn emit_party(seed: i32) {
    #[cfg(test)]
    trace(format!("party {}", seed));
    if let Some(api) = BRIDGE.get() {
        unsafe {
            (api.emit_party)(seed);
        }
    }
}

pub fn emit_mini_ping(color_hex: &str) {
    #[cfg(test)]
    trace(format!("miniPing {}", color_hex));
    if let Some(api) = BRIDGE.get() {
        unsafe {
            (api.emit_mini_ping)(color_hex.as_ptr(), color_hex.len());
        }
    }
}

pub fn emit_shake() {
    #[cfg(test)]
    trace("shake".to_string());
    if let Some(api) = BRIDGE.get() {
        unsafe {
            (api.emit_shake)();
        }
    }
}

pub fn emit_focus(target: &str) {
    #[cfg(test)]
    trace(format!("focus {}", target));
    if let Some(api) = BRIDGE.get() {
        unsafe {
            (api.emit_focus)(target.as_ptr(), target.len());
        }
    }
}

pub fn emit_settings_search(query: &str) {
    #[cfg(test)]
    trace(format!("settingsSearch {}", query));
    if let Some(api) = BRIDGE.get() {
        unsafe {
            (api.emit_settings_search)(query.as_ptr(), query.len());
        }
    }
}

/// Record the island window for `seconds` into `<dir>`: a PNG per frame and `frames.txt` with
/// their times (see `flux_qt_record`). Returns at once; the recording runs on the GUI thread's timer.
pub fn record(dir: &str, seconds: f64) {
    if let Some(api) = BRIDGE.get() {
        unsafe {
            (api.record)(dir.as_ptr(), dir.len(), seconds);
        }
    }
}

/// Save every visible app window to `<dir>/<prefix>-<window>.png` (see `flux_qt_snap`).
pub fn snap(dir: &str, prefix: &str) {
    if let Some(api) = BRIDGE.get() {
        unsafe {
            (api.snap)(dir.as_ptr(), dir.len(), prefix.as_ptr(), prefix.len());
        }
    }
}

pub fn sync_tray(dnd_on: bool, caffeine_on: bool) {
    #[cfg(test)]
    trace(format!("tray dnd={} caffeine={}", dnd_on, caffeine_on));
    if let Some(api) = BRIDGE.get() {
        unsafe {
            (api.sync_tray)(dnd_on, caffeine_on);
        }
    }
}

/// How often the bridge calls back into `on_tick` (events still wake it immediately).
pub fn set_tick_ms(ms: i32) {
    #[cfg(test)]
    trace(format!("tick {}", ms));
    if let Some(api) = BRIDGE.get() {
        unsafe {
            (api.set_tick_ms)(ms);
        }
    }
}

pub fn set_fast_tick(fast_16ms: bool) {
    if let Some(api) = BRIDGE.get() {
        unsafe {
            (api.set_fast_tick)(fast_16ms);
        }
    }
}

/// Live spectrum for the equalizer bars. Safe to call from any thread (the bridge queues it
/// to the GUI thread); `live: false` hands the bars back to their built-in animation.
pub fn post_viz(levels: &[f32], live: bool) {
    if let Some(api) = BRIDGE.get() {
        unsafe {
            (api.post_viz)(levels.as_ptr(), levels.len(), live);
        }
    }
}

pub fn wake_main_thread() {
    if let Some(api) = BRIDGE.get() {
        unsafe {
            (api.wake)();
        }
    }
}

pub fn quit_app() {
    #[cfg(test)]
    trace("quit".to_string());
    if let Some(api) = BRIDGE.get() {
        unsafe {
            (api.quit)();
        }
    }
}

pub trait QtHandler {
    fn on_ready(&mut self);
    fn on_tick(&mut self);
    fn on_action(&mut self, action: &str, payload: Value);
    fn on_island_hwnd(&mut self, hwnd: HWND);
    fn on_aux_hwnd(&mut self, kind: &str, hwnd: HWND);
}

unsafe extern "C" fn tramp_ready<H: QtHandler>(ud: *mut c_void) {
    if !ud.is_null() {
        (*(ud as *mut H)).on_ready();
    }
}

unsafe extern "C" fn tramp_tick<H: QtHandler>(ud: *mut c_void) {
    if !ud.is_null() {
        (*(ud as *mut H)).on_tick();
    }
}

unsafe extern "C" fn tramp_action<H: QtHandler>(
    ud: *mut c_void,
    action: *const u8,
    action_len: usize,
    payload_json: *const u8,
    payload_len: usize,
) {
    if ud.is_null() || action.is_null() {
        return;
    }
    let act = String::from_utf8_lossy(slice::from_raw_parts(action, action_len));
    let val = if !payload_json.is_null() && payload_len > 0 {
        let js = slice::from_raw_parts(payload_json, payload_len);
        serde_json::from_slice::<Value>(js).unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    (*(ud as *mut H)).on_action(&act, val);
}

unsafe extern "C" fn tramp_island_hwnd<H: QtHandler>(ud: *mut c_void, hwnd: *mut c_void) {
    if !ud.is_null() {
        (*(ud as *mut H)).on_island_hwnd(HWND(hwnd));
    }
}

unsafe extern "C" fn tramp_aux_hwnd<H: QtHandler>(
    ud: *mut c_void,
    kind: *const u8,
    kind_len: usize,
    hwnd: *mut c_void,
) {
    if !ud.is_null() && !kind.is_null() {
        let k = String::from_utf8_lossy(slice::from_raw_parts(kind, kind_len));
        (*(ud as *mut H)).on_aux_hwnd(&k, HWND(hwnd));
    }
}

/// The app can't show its own UI without the bridge: a plain message box says what's wrong and how
/// to fix it, instead of the island silently not starting (a --silent start at sign-in included).
fn tell_broken_install(err: &str) {
    use crate::app_info::{APP_NAME, REPO};
    let fix = if REPO.is_empty() {
        "Install it again.".to_string()
    } else {
        format!("Install it again with the latest setup from github.com/{}/releases.", REPO)
    };
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let text = to_wide_str(&format!(
        "{} can't start: its files don't belong together.\n\n{}\n\n({})",
        APP_NAME, fix, err
    ));
    let title = to_wide_str(APP_NAME);
    unsafe {
        MessageBoxW(None, PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()), MB_OK | MB_ICONERROR);
    }
}

pub fn run_qt_app<H: QtHandler>(handler: &mut H, renderer_mode: i32) -> i32 {
    let api = match ensure_bridge() {
        Ok(a) => a,
        Err(err) => {
            log_write(&format!("Qt bridge load failed: {}", err));
            eprintln!("Qt bridge load failed: {}", err);
            tell_broken_install(&err);
            return 3;
        }
    };
    let cb = FluxRustCallbacks {
        on_ready: tramp_ready::<H>,
        on_tick: tramp_tick::<H>,
        on_action: tramp_action::<H>,
        on_island_hwnd: tramp_island_hwnd::<H>,
        on_aux_hwnd: tramp_aux_hwnd::<H>,
        on_get_image: cb_get_image,
        user_data: handler as *mut H as *mut c_void,
    };
    unsafe { (api.run)(&cb, renderer_mode) }
}
