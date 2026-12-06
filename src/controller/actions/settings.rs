//! Settings window.

use super::*;
use crate::app_info::data_dir;
use crate::installer;
use crate::launcher::{purity_from_choice, shell_open};
use crate::store::{protect, set_startup, DEFAULT_HOTKEYS};
use std::process::Command;

impl AppController {
    pub(super) fn act_settings(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            "settings:open" => {
                let sec = val_str(&payload);
                self.open_settings(if sec.is_empty() { None } else { Some(&sec) });
            }
            "settings:close" => {
                self.windows.close_settings();
                self.store.save_settings();
                self.push_windows();
            }
            // The sidebar changed the open section: remember it, so the next push of the windows
            // data carries it (no push of its own, the window already shows it).
            "settings:section" => self.windows.set_section(val_str(&payload)),
            "settings:set" => {
                let key = payload.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let raw_v = match payload.get("value") {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Bool(b)) => b.to_string(),
                    Some(Value::Number(n)) => n.to_string(),
                    _ => String::new(),
                };
                self.set_setting(&key, &raw_v, now);
            }
            "settings:setStartup" => {
                let on = val_bool(&payload, false);
                let exe = if installer::is_installed() { Some(installer::installed_exe()) } else { None };
                set_startup(on, exe.as_deref());
                self.push_settings();
                self.push_windows();
            }
            "settings:previewWelcome" => self.preview_welcome(),
            "settings:sampleEvent" => {
                let sample = ToastEvent::system("sample", PRI_SYSTEM, self.store.s.system_ms.max(1500) as u64)
                    .glyph("\u{E945}")
                    .accent(self.accent())
                    .title("Motion preview")
                    .subtitle("Spring physics & transitions live");
                self.post_toast(sample);
            }
            "settings:resetCustomTheme" => {
                let s = &mut self.store.s;
                s.custom_accent = "#7aa2f7".into();
                s.custom_accent2 = "#bb9af7".into();
                s.tint_hue = 0.64;
                s.tint_strength = 0.25;
                s.depth = 0.4;
                self.store.save_settings();
                self.push_theme();
                self.push_settings();
            }
            "settings:resetPos" => {
                self.store.s.offset_x = 0;
                self.store.s.offset_y = 0;
                self.sched.save_due = None;
                self.store.save_settings();
                self.push_settings();
                self.push_island();
                self.update_topology();
            }
            "settings:movePage" => {
                let k = payload.get("key").and_then(|v| v.as_str()).unwrap_or("");
                let dir = payload.get("dir").and_then(|v| v.as_i64()).unwrap_or(0) as isize;
                let mut order = self.ordered_pages(true);
                if let Some(pos) = order.iter().position(|x| x == k) {
                    let next = pos as isize + dir;
                    if next >= 0 && (next as usize) < order.len() {
                        order.swap(pos, next as usize);
                        self.store.s.page_order = order;
                        self.pages_changed();
                    }
                }
            }
            "settings:togglePageVis" => {
                let k = val_str(&payload);
                if k != "home" && ALL_PAGES.contains(&k.as_str()) {
                    let hidden = &mut self.store.s.hidden_pages;
                    if let Some(pos) = hidden.iter().position(|x| x == &k) {
                        hidden.remove(pos);
                    } else {
                        hidden.push(k);
                    }
                    self.pages_changed();
                }
            }
            "settings:resetPages" => {
                self.store.s.page_order.clear();
                self.store.s.hidden_pages.clear();
                self.pages_changed();
            }
            "settings:toggleHomeTile" => {
                let id = val_str(&payload);
                let mut tiles = crate::features::pages::home_shortcuts(&self.store.s);
                if let Some(pos) = tiles.iter().position(|x| x == &id) {
                    if tiles.len() > 1 {
                        tiles.remove(pos);
                    }
                } else if tiles.len() < 5 {
                    tiles.push(id);
                }
                self.store.s.home_tiles = tiles;
                self.pages_changed();
            }
            "settings:resetHomeTiles" => {
                self.store.s.home_tiles.clear();
                self.pages_changed();
            }
            "settings:toggleSystemEventsMaster" => {
                let on = val_bool(&payload, true);
                let s = &mut self.store.s;
                for flag in [
                    &mut s.ev_volume,
                    &mut s.ev_brightness,
                    &mut s.ev_charging,
                    &mut s.ev_low_battery,
                    &mut s.ev_network,
                    &mut s.ev_bluetooth,
                    &mut s.ev_display,
                    &mut s.ev_mic,
                    &mut s.ev_clipboard,
                ] {
                    *flag = on;
                }
                self.store.save_settings();
                self.push_settings();
            }
            "settings:setMutedCsv" => {
                self.store.s.notify_muted = val_str(&payload)
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                self.store.save_settings();
                self.push_settings();
            }
            "settings:toggleMuteApp" => {
                let app = val_str(&payload);
                if !app.is_empty() {
                    let low = app.to_ascii_lowercase();
                    let muted = &mut self.store.s.notify_muted;
                    if let Some(pos) = muted.iter().position(|m| low.contains(&m.to_ascii_lowercase())) {
                        muted.remove(pos);
                    } else {
                        muted.push(app);
                    }
                    self.store.save_settings();
                    self.push_settings();
                }
            }
            "settings:setHotkey" => {
                let id = payload.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let combo = payload.get("combo").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if !id.is_empty() {
                    self.store.s.hotkeys.insert(id, combo);
                    self.hotkeys_changed();
                }
            }
            "settings:resetHotkey" => {
                let id = val_str(&payload);
                if let Some(&(_, def_c, _)) = DEFAULT_HOTKEYS.iter().find(|&&(k, _, _)| k == id) {
                    self.store.s.hotkeys.insert(id, def_c.to_string());
                    self.hotkeys_changed();
                }
            }
            "settings:resetAllHotkeys" => {
                for &(id, def_c, _) in DEFAULT_HOTKEYS {
                    self.store.s.hotkeys.insert(id.to_string(), def_c.to_string());
                }
                self.hotkeys_changed();
            }
            // Settings → Mouse & animation → What moves: one moment on or off (its pace, curve and
            // style in the config file stay), or every moment back to as designed
            "settings:setMoment" => {
                let name = payload.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let on = payload.get("on").and_then(|v| v.as_bool()).unwrap_or(true);
                if crate::motion::set_on(&mut self.store.s.animations, name, on) {
                    self.store.save_settings();
                    self.push_theme();
                    self.push_settings();
                }
            }
            "settings:resetMoments" => {
                self.store.s.animations.clear();
                self.store.save_settings();
                self.push_theme();
                self.push_settings();
            }
            "settings:reindexApps" => self.launcher.apps_mut().reindex(self.sink.clone()),
            "settings:resetLaunchCounts" => {
                self.store.s.launch_counts.clear();
                self.store.save_settings();
            }
            "settings:openDataDir" => {
                let _ = Command::new("explorer.exe").arg(data_dir()).spawn();
            }
            "settings:openConfig" => self.open_config_file(),
            "settings:openUrl" => {
                let u = val_str(&payload);
                if !u.is_empty() {
                    shell_open(&u);
                }
            }
            "settings:restart" => self.restart_app(),
            "settings:party" => self.trigger_party(),
            _ => {}
        }
    }

    /// One setting changed in the Settings window (`key` = settings.json name). Most settings
    /// refresh every page that could show them; the ones changed by dragging a slider or clicking
    /// repeatedly take a cheap path with a debounced write.
    fn set_setting(&mut self, key: &str, raw_v: &str, now: Instant) {
        let low = key.to_ascii_lowercase();
        match low.as_str() {
            "wallhavenkeyplain" => {
                self.store.s.wallhaven_key_enc = protect(raw_v);
                self.store.save_settings();
                self.push_settings();
                self.invalidate_online_wallpapers();
                return;
            }
            "wallhavenpurity" => {
                if let Ok(ch) = raw_v.parse::<i32>() {
                    self.store.s.wallhaven_purity = ch;
                    self.store.s.wallhaven_purity_bits = purity_from_choice(ch).to_string();
                    self.store.save_settings();
                    self.push_settings();
                    self.invalidate_online_wallpapers();
                    return;
                }
            }
            "donotdisturb" => {
                self.set_do_not_disturb(matches!(raw_v, "true" | "1"));
                return;
            }
            _ => {}
        }
        if !self.store.s.set_by_name(key, raw_v) {
            return;
        }
        match low.as_str() {
            // Geometry sliders fire on every mouse move while dragged: refreshing every slice
            // (shelf re-extracts shell thumbnails, wallpapers, AI...) and writing settings.json each
            // time froze the main thread. Only the island and the settings page depend on these,
            // and the disk write is debounced.
            "offsetx" | "offsety" | "scale" | "expandedwidth" | "size" => {
                self.sched.save_due = Some(now + Duration::from_millis(500));
                self.push_settings();
                self.push_island();
                self.update_topology();
                return;
            }
            // The other sliders fire on every move too: only what shows them, one write at the end.
            // Colors and motion …
            "depth" | "tinthue" | "tintstrength" | "outlinewidth" | "animcustom" => {
                self.sched.save_due = Some(now + Duration::from_millis(500));
                self.push_theme();
                self.push_settings();
                return;
            }
            // … numbers only Settings shows (or reads when the moment comes) …
            "appnotifyms" | "criticalbattery" | "lowbattery" | "hoverdelay" | "osdms" | "systemms"
            | "trackms" => {
                self.sched.save_due = Some(now + Duration::from_millis(500));
                self.push_settings();
                return;
            }
            // … and the Shelf's and the to-do list's limits, which their pages show
            "shelfmax" => {
                self.sched.save_due = Some(now + Duration::from_millis(500));
                self.push_settings();
                self.publish_shelf();
                return;
            }
            "todomax" => {
                self.sched.save_due = Some(now + Duration::from_millis(500));
                self.push_settings();
                self.push_todos();
                return;
            }
            // only Home and the settings page show it; fetch for the new city now
            "weathercity" | "weatherfahrenheit" => {
                self.store.save_settings();
                self.reset_weather();
                return;
            }
            "lyrics" => {
                self.store.save_settings();
                self.reset_lyrics();
                self.push_settings();
                return;
            }
            // clicked a few times in a row: one write; only lyrics depend on it
            "lyricsdelay" => {
                self.sched.save_due = Some(now + Duration::from_millis(600));
                self.push_settings();
                self.push_lyrics();
                self.update_pill_lyric(now);
                return;
            }
            // off means forgotten, not hidden
            "cliphistory" if !self.store.s.clip_history => {
                self.clip.history_mut().clear();
                self.publish_shelf();
            }
            "linuxwinkeys" => self.svc.apply_winkeys(&self.store.s),
            // the file index is walked again (or let go of, when it's turned off)
            "filesearch" | "filesearchfolders" => self.launcher.reset_files(now),
            "onlineprovider" => self.walls.clear_query(),
            _ => {}
        }
        let online_changed = matches!(
            low.as_str(),
            "onlineprovider" | "onlinesort" | "wallhavenpuritybits" | "wallhavencategories" | "wallhavenatleast"
        );
        self.store.save_settings();
        self.push_theme();
        self.push_settings();
        self.push_timer();
        self.push_shelf();
        self.push_ai();
        if online_changed {
            self.invalidate_online_wallpapers();
        } else {
            self.push_wallpapers();
        }
        self.push_island();
        self.update_topology();
    }

    /// Page order, hidden pages or Home's tiles changed.
    fn pages_changed(&mut self) {
        self.store.save_settings();
        self.push_settings();
        self.push_island();
    }

    fn hotkeys_changed(&mut self) {
        self.svc.apply_hotkeys(&self.store.s);
        self.store.save_settings();
        self.push_settings();
    }

    pub fn open_settings(&mut self, section: Option<&str>) {
        if self.windows.open_settings(section).as_deref() == Some("about") {
            self.svc.check_updates_if_idle();
        }
        self.push_settings();
        self.push_windows();
    }
}
