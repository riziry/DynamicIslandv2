// Single-file installer for the app (Flux Island; its name and version come from ../Cargo.toml).
//
// It carries the release zip (built in by build.rs), unpacks it to a temporary folder and hands over
// to the app's own installer, `FluxIsland.exe --install`. So there is exactly one install and
// uninstall path: the same per-user folder (%LOCALAPPDATA%\Programs\FluxIsland), Start menu entry,
// start-with-Windows entry and Apps & features entry as the setup wizard inside the app. Settings and
// to-dos (%APPDATA%\FluxIsland) stay as they are; an install from before the rename
// (DynamicIsland) has its data folder and install moved over by the app (see src/migrate.rs).
//
//   FluxIsland-Setup.exe            asks first, shows progress, then starts the installed app
//   FluxIsland-Setup.exe --silent   no questions, no window, doesn't start the app; exit code 0 = installed

#![windows_subsystem = "windows"]

use std::env;
use std::fs;
use std::io::{self, Cursor};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, GetSysColorBrush, UpdateWindow, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_WINDOW,
    DEFAULT_CHARSET, DEFAULT_PITCH, FF_DONTCARE, FW_NORMAL, OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::{
    InitCommonControlsEx, ICC_PROGRESS_CLASS, INITCOMMONCONTROLSEX, PBM_SETPOS, PROGRESS_CLASSW,
};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetSystemMetrics, LoadCursorW, LoadIconW, MessageBoxW, PostMessageW, PostQuitMessage,
    RegisterClassExW, SendMessageW, SetWindowTextW, ShowWindow, TranslateMessage, IDC_ARROW, IDYES,
    MB_ICONERROR, MB_ICONQUESTION, MB_OK, MB_SETFOREGROUND, MB_YESNO, MESSAGEBOX_STYLE, MSG,
    SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_DESTROY, WM_SETFONT,
    WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_VISIBLE,
};

/// The release zip (empty when built without FLUX_SETUP_PAYLOAD)
static PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.zip"));
const VERSION: &str = env!("FLUX_SETUP_VERSION");
/// The app's name as people see it (`[package.metadata.app] name` in ../Cargo.toml)
const NAME: &str = env!("FLUX_SETUP_NAME");
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const STEP_UNPACK: usize = 1;
const STEP_CLOSE: usize = 2;
const STEP_INSTALL: usize = 3;
const WM_SETUP_STEP: u32 = WM_APP + 1; // wparam: step, lparam: percent
const WM_SETUP_DONE: u32 = WM_APP + 2;

static OUTCOME: Mutex<Option<Result<(), String>>> = Mutex::new(None);
/// (status label, progress bar), as raw handles
static CONTROLS: Mutex<Option<(isize, isize)>> = Mutex::new(None);

fn install_dir() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Programs")
        .join("FluxIsland")
}

fn installed_exe() -> PathBuf {
    install_dir().join("FluxIsland.exe")
}

/// The exe of an install from before the rename (Dynamic Island, up to 2.6.0)
fn legacy_installed_exe() -> PathBuf {
    install_dir().with_file_name("DynamicIsland").join("DynamicIsland.exe")
}

/// What a running island's exe is called: this version's, and the one before the rename (v1 too)
const ISLAND_EXES: [&str; 2] = ["FluxIsland.exe", "DynamicIsland.exe"];

fn message(text: &str, style: MESSAGEBOX_STYLE) -> windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_RESULT {
    let title = HSTRING::from(format!("{} {} Setup", NAME, VERSION));
    unsafe { MessageBoxW(None, &HSTRING::from(text), &title, style | MB_SETFOREGROUND) }
}

fn main() {
    let silent = env::args()
        .skip(1)
        .any(|a| a.eq_ignore_ascii_case("--silent") || a.eq_ignore_ascii_case("/s"));

    // one setup at a time (a second double-click while it works does nothing)
    let _single = unsafe { CreateMutexW(None, true, w!("FluxIsland_Setup")) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return;
    }

    if PAYLOAD.is_empty() {
        if !silent {
            message("This setup was built without the app inside it.", MB_OK | MB_ICONERROR);
        }
        std::process::exit(2);
    }

    if silent {
        let ok = install(&|_, _| {}).is_ok();
        std::process::exit(if ok { 0 } else { 1 });
    }

    let updating = installed_exe().is_file();
    let question = if !updating && legacy_installed_exe().is_file() {
        format!(
            "Update Dynamic Island to {NAME} {VERSION}?\n\n\
             Dynamic Island is now called {NAME}. It moves to\n\
             %LOCALAPPDATA%\\Programs\\FluxIsland\n\
             and your settings, to-dos and chats move along to %APPDATA%\\FluxIsland.\n\n\
             If the island is running, it closes for a moment and starts again when the update is done."
        )
    } else if updating {
        format!(
            "Update {NAME} to {VERSION}?\n\n\
             If the island is running, it closes for a moment and starts again when the update is done. \
             Your settings, to-dos and chats stay as they are."
        )
    } else {
        format!(
            "Install {NAME} {VERSION}?\n\n\
             It installs for your Windows user only (no admin rights needed) into\n\
             %LOCALAPPDATA%\\Programs\\FluxIsland\n\n\
             You get a Start menu entry, it starts with Windows, and you can remove it any time from \
             Settings → Apps → Installed apps."
        )
    };
    if message(&question, MB_YESNO | MB_ICONQUESTION) != IDYES {
        return;
    }

    run_with_progress();

    match OUTCOME.lock().ok().and_then(|mut o| o.take()) {
        Some(Ok(())) => {
            // done: start the installed copy (first start shows the setup wizard)
            let _ = Command::new(installed_exe()).current_dir(install_dir()).spawn();
        }
        Some(Err(e)) => {
            message(&format!("{NAME} could not be installed.\n\n{e}"), MB_OK | MB_ICONERROR);
        }
        None => {}
    }
}

// ---- the work ------------------------------------------------------------------------------------

/// Unpack → close a running island → `--install`. `report(step, percent)` drives the progress window.
fn install(report: &dyn Fn(usize, u32)) -> Result<(), String> {
    let tmp = env::temp_dir().join(format!("FluxIsland-Setup-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(|e| format!("Couldn't create a temporary folder ({e})."))?;

    let result = (|| {
        unpack(&tmp, report)?;
        let exe = tmp.join("FluxIsland.exe");
        if !exe.is_file() {
            return Err("The setup's payload has no FluxIsland.exe.".to_string());
        }

        // a running island (this version, or one from before the rename) holds its exe open: ask it to
    // quit, the way its tray menu does (`--ipc` reaches the old ones too)
        report(STEP_CLOSE, 78);
        close_running_island(&exe)?;

        report(STEP_INSTALL, 86);
        let status = Command::new(&exe)
            .arg("--install")
            .current_dir(&tmp)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Couldn't start the installer ({e})."))?;
        if !status.success() {
            return Err("The app's installer reported a problem. Details are in\n\
                        %APPDATA%\\FluxIsland\\error.log"
                .to_string());
        }
        report(STEP_INSTALL, 100);
        Ok(())
    })();

    let _ = fs::remove_dir_all(&tmp);
    result
}

fn unpack(dst: &Path, report: &dyn Fn(usize, u32)) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(PAYLOAD))
        .map_err(|e| format!("The setup's payload is damaged ({e})."))?;
    let total = zip.len().max(1);
    report(STEP_UNPACK, 2);
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| format!("The setup's payload is damaged ({e})."))?;
        // never write outside the temporary folder
        let Some(rel) = entry.enclosed_name() else { continue };
        let out = dst.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|e| format!("Couldn't unpack {} ({e}).", out.display()))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Couldn't unpack {} ({e}).", parent.display()))?;
        }
        let mut file = fs::File::create(&out).map_err(|e| format!("Couldn't unpack {} ({e}).", out.display()))?;
        io::copy(&mut entry, &mut file).map_err(|e| format!("Couldn't unpack {} ({e}).", out.display()))?;
        if i % 24 == 0 {
            report(STEP_UNPACK, 2 + (i * 72 / total) as u32);
        }
    }
    Ok(())
}

fn island_running() -> bool {
    Command::new("tasklist")
        .args(["/NH", "/FO", "CSV"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| {
            let list = String::from_utf8_lossy(&o.stdout).to_ascii_lowercase();
            ISLAND_EXES.iter().any(|exe| list.contains(&format!("\"{}\"", exe.to_ascii_lowercase())))
        })
        .unwrap_or(false)
}

fn close_running_island(ipc_exe: &Path) -> Result<(), String> {
    if !island_running() {
        return Ok(());
    }
    let _ = Command::new(ipc_exe)
        .args(["--ipc", "quit"])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    let asked = Instant::now();
    while island_running() && asked.elapsed() < Duration::from_secs(6) {
        thread::sleep(Duration::from_millis(250));
    }
    if island_running() {
        // didn't answer: the installer has to replace its files, so close it the hard way
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", ISLAND_EXES[0], "/IM", ISLAND_EXES[1]])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        thread::sleep(Duration::from_millis(600));
    }
    if island_running() {
        return Err(format!("{NAME} is still running. Quit it from its tray icon, then run the setup again."));
    }
    Ok(())
}

// ---- the progress window -------------------------------------------------------------------------

fn run_with_progress() {
    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_PROGRESS_CLASS,
        };
        let _ = InitCommonControlsEx(&icc);

        let hinst: HINSTANCE = GetModuleHandleW(None).map(|h| h.into()).unwrap_or_default();
        let class = w!("FluxIslandSetup");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            // resource 1: the app icon (see build.rs)
            hIcon: LoadIconW(hinst, PCWSTR(1 as *const u16)).unwrap_or_default(),
            hIconSm: LoadIconW(hinst, PCWSTR(1 as *const u16)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let dpi = GetDpiForSystem().max(96) as i32;
        let px = |v: i32| v * dpi / 96;
        let (w, h) = (px(440), px(140));
        let x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;
        let title = HSTRING::from(format!("{} {} Setup", NAME, VERSION));
        // caption only: no close box, the install can't be stopped half-way
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            &title,
            WS_CAPTION,
            x,
            y,
            w,
            h,
            None,
            None,
            hinst,
            None,
        ) else {
            // no window: install anyway, without progress
            *OUTCOME.lock().unwrap() = Some(install(&|_, _| {}));
            return;
        };

        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let inner = rc.right - rc.left - px(48);
        let font = CreateFontW(
            -(9 * dpi / 72),
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            w!("Segoe UI"),
        );
        let label = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            &HSTRING::from(format!("Unpacking {} {}…", NAME, VERSION)),
            WS_CHILD | WS_VISIBLE,
            px(24),
            px(22),
            inner,
            px(22),
            hwnd,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();
        SendMessageW(label, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        let bar = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PROGRESS_CLASSW,
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE,
            px(24),
            px(54),
            inner,
            px(16),
            hwnd,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();
        *CONTROLS.lock().unwrap() = Some((label.0 as isize, bar.0 as isize));

        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = UpdateWindow(hwnd);

        let target = hwnd.0 as isize;
        thread::spawn(move || {
            let post = |msg: u32, step: usize, pct: u32| {
                let _ = PostMessageW(HWND(target as *mut _), msg, WPARAM(step), LPARAM(pct as isize));
            };
            let outcome = install(&|step, pct| post(WM_SETUP_STEP, step, pct));
            *OUTCOME.lock().unwrap() = Some(outcome);
            post(WM_SETUP_DONE, 0, 0);
        });

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_SETUP_STEP => {
                if let Some((label, bar)) = *CONTROLS.lock().unwrap() {
                    let text = match wparam.0 {
                        STEP_UNPACK => format!("Unpacking {} {}…", NAME, VERSION),
                        STEP_CLOSE => "Closing the running island…".to_string(),
                        _ => "Installing…".to_string(),
                    };
                    let _ = SetWindowTextW(HWND(label as *mut _), &HSTRING::from(text));
                    SendMessageW(HWND(bar as *mut _), PBM_SETPOS, WPARAM(lparam.0 as usize), LPARAM(0));
                }
                LRESULT(0)
            }
            WM_SETUP_DONE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            // no stopping half-way (there is no close box either; this covers Alt+F4)
            WM_CLOSE => LRESULT(0),
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
