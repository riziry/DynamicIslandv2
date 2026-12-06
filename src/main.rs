#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]
#![recursion_limit = "512"]

mod ai;
mod app_info;
mod clipboard;
mod config;
mod controller;
mod dragdrop;
mod features;
mod games;
mod gfx;
mod installer;
mod ipc;
mod launcher;
mod lyrics;
mod markdown;
mod migrate;
mod motion;
mod physics;
mod qt;
mod services;
mod store;
mod theme;
mod updater;
mod weather;
mod win_msg;

use controller::AppController;
use std::env;
use std::thread;
use std::time::Duration;
use store::Store;
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::CreateMutexW;

fn main() {
    app_info::mark_process_start();
    let args: Vec<String> = env::args().skip(1).collect();

    // 1. `--uninstall`
    if args.iter().any(|a| a.eq_ignore_ascii_case("--uninstall")) {
        installer::uninstall();
        return;
    }

    // 1b. `--install [--desktop | --no-desktop] [--no-startup]`: the setup wizard's Install step
    // without the UI. Copies this build (exe + Qt runtime + fonts) to %LOCALAPPDATA%\Programs\FluxIsland,
    // adds the Start menu entry and "Apps & features" entry, and (unless --no-startup) points
    // start-with-Windows at the installed copy. A desktop shortcut that's already there stays unless
    // --no-desktop. An install from before the rename (DynamicIsland) is moved over: its data folder
    // first (unless that old island still runs), its start-up entry, Apps & features entry and
    // folder at the end (see migrate.rs).
    if args.iter().any(|a| a.eq_ignore_ascii_case("--install")) {
        if !migrate::legacy_island_running() {
            migrate::data();
        }
        let has = |f: &str| args.iter().any(|a| a.eq_ignore_ascii_case(f));
        let desktop = has("--desktop") || (!has("--no-desktop") && installer::has_desktop_shortcut());
        let startup = !args.iter().any(|a| a.eq_ignore_ascii_case("--no-startup"));
        match installer::install(desktop) {
            Ok(()) => {
                if startup {
                    store::set_startup(true, Some(&installer::installed_exe()));
                }
                app_info::log_write(&format!(
                    "installed to {} (startup: {})",
                    installer::install_dir().display(),
                    startup
                ));
                std::process::exit(0);
            }
            Err(e) => {
                app_info::log_write(&format!("install failed: {}", e));
                std::process::exit(1);
            }
        }
    }

    // 2. `--ipc <cmd> [args...]`
    if let Some(pos) = args.iter().position(|a| a.eq_ignore_ascii_case("--ipc")) {
        let payload: Vec<String> = args[pos + 1..].to_vec();
        if payload.is_empty() {
            std::process::exit(1);
        }
        let ok = ipc::send(&payload);
        std::process::exit(if ok { 0 } else { 1 });
    }

    let is_restart = args.iter().any(|a| a.eq_ignore_ascii_case("--restart"));
    let silent = args.iter().any(|a| a.eq_ignore_ascii_case("--silent"));
    if is_restart {
        thread::sleep(Duration::from_millis(800));
    }

    // 3. One island at a time: `FluxIsland_SingleInstance`, and the mutex islands from before the
    // rename hold (an old one that's running is asked to quit). Only then is the old data folder
    // moved, with nothing left writing to it.
    let mutex_handle = unsafe {
        let h = CreateMutexW(None, true, w!("FluxIsland_SingleInstance")).unwrap_or_default();
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = ipc::send(&["expand".to_string()]);
            if !h.0.is_null() {
                let _ = CloseHandle(h);
            }
            return;
        }
        h
    };
    let Some(legacy_mutex) = migrate::take_legacy_mutex() else {
        unsafe {
            let _ = CloseHandle(mutex_handle);
        }
        return;
    };
    migrate::data();
    migrate::carry_over_startup();

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    app_info::startup_mark("main");
    let store = Store::load();
    app_info::startup_mark("settings loaded");
    let renderer_mode = store.s.renderer;
    let mut ctrl = AppController::new(store, silent);
    app_info::startup_mark("controller built");

    let code = qt::run_qt_app(&mut ctrl, renderer_mode);
    // where the song was, for a restart in the middle of it
    ctrl.save_media_resume();

    for h in [mutex_handle, legacy_mutex] {
        if !h.0.is_null() {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
    }
    std::process::exit(code);
}
