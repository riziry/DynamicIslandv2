//! For offscreen QML sims: the slices QML would get, from a real controller, written as JSON.
//!
//! `FLUX_SIM_APPDATA=<folder with a FluxIsland\settings.json copy> FLUX_SIM_OUT=<folder>
//!  cargo test dump_slices_for_qml_sims -- --ignored`
//!
//! APPDATA points at the copy, so the real data folder is never read or written.

use super::*;
use crate::app_info::data_dir;
use std::fs;

#[test]
#[ignore]
fn dump_slices_for_qml_sims() {
    let appdata = std::env::var("FLUX_SIM_APPDATA").expect("FLUX_SIM_APPDATA");
    let out = std::path::PathBuf::from(std::env::var("FLUX_SIM_OUT").expect("FLUX_SIM_OUT"));
    std::env::set_var("APPDATA", &appdata);
    assert!(data_dir().starts_with(&appdata), "data_dir was read before APPDATA was set");

    let store = Store::load();
    let mut ctrl = AppController::new(store, true);
    ctrl.push_all_slices();
    let names = [
        "theme", "settings", "island", "activeEvent", "media", "timer", "todos", "shelf", "stats",
        "ai", "games", "launcher", "wallpapers", "windows", "lyrics",
    ];
    let _ = fs::create_dir_all(&out);
    let write_all = |suffix: &str| {
        crate::qt::CAPTURED_SLICES.with(|c| {
            for (id, v) in c.borrow().iter() {
                let name = names.get(*id as usize).copied().unwrap_or("unknown");
                let file = out.join(format!("{}{}.json", name, suffix));
                fs::write(file, serde_json::to_string_pretty(v).unwrap()).unwrap();
            }
        });
    };
    write_all("");
    // and the island open on Home (`island_open.json`, …), for sims of the open / close morph
    crate::qt::CAPTURED_SLICES.with(|c| c.borrow_mut().clear());
    ctrl.expand(Some("home"), true);
    write_all("_open");
}

/// What building the controller costs, piece by piece:
/// `cargo test --release controller_build_cost -- --ignored --nocapture`
#[test]
#[ignore]
fn controller_build_cost() {
    use std::time::Instant;
    let t = |label: &str, f: &mut dyn FnMut()| {
        let t0 = Instant::now();
        f();
        println!("{:>7.1} ms  {}", t0.elapsed().as_secs_f64() * 1000.0, label);
    };
    t("Store::load", &mut || drop(Store::load()));
    t("current_wallpaper_seed", &mut || { let _ = crate::launcher::current_wallpaper_seed(); });
    t("current_wallpaper_path", &mut || drop(crate::launcher::current_wallpaper_path()));
    t("query_battery", &mut || { let _ = crate::services::power_sys::query_battery(); });
    t("SystemPage::new", &mut || drop(crate::features::system::SystemPage::new()));
    t("GamesState::new", &mut || drop(GamesState::new()));
    t("AiChat::new", &mut || drop(crate::features::ai_chat::AiChat::new(Instant::now())));
    let store = Store::load();
    t("AppController::new (all)", &mut || {});
    let t0 = Instant::now();
    let c = AppController::new(store, true);
    println!("{:>7.1} ms  AppController::new (all)", t0.elapsed().as_secs_f64() * 1000.0);
    drop(c);
}
