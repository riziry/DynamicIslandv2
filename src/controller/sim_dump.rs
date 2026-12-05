//! For offscreen QML sims: the slices QML would get, from a real controller, written as JSON.
//!
//! `DI_SIM_APPDATA=<folder with a DynamicIsland\settings.json copy> DI_SIM_OUT=<folder>
//!  cargo test dump_slices_for_qml_sims -- --ignored`
//!
//! APPDATA points at the copy, so the real data folder is never read or written.

use super::*;
use crate::app_info::data_dir;
use std::fs;

#[test]
#[ignore]
fn dump_slices_for_qml_sims() {
    let appdata = std::env::var("DI_SIM_APPDATA").expect("DI_SIM_APPDATA");
    let out = std::path::PathBuf::from(std::env::var("DI_SIM_OUT").expect("DI_SIM_OUT"));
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
