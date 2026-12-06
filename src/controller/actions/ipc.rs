//! Full `--ipc` command handler (the same commands as v1, so existing scripts keep working) and the debug event simulator.

use super::*;
use crate::ai::save_image_file;
use crate::app_info::log_write;
use crate::features::toasts::{PRI_CHARGING, PRI_DROP, PRI_NOTIFICATION, PRI_TRACK, PRI_URGENT};

impl AppController {
    pub fn handle_ipc(&mut self, parts: &[String]) {
        let Some(cmd_raw) = parts.first() else { return };
        let cmd = cmd_raw.trim().to_ascii_lowercase();
        let arg1 = parts.get(1).map(|s| s.as_str()).unwrap_or("");
        let rest = if parts.len() > 1 { parts[1..].join(" ") } else { String::new() };
        let page_arg = if !arg1.is_empty() && ALL_PAGES.contains(&arg1) { Some(arg1) } else { None };

        match cmd.as_str() {
            "toggle" => self.execute_hotkey_action("toggle"),
            "expand" => self.expand(page_arg, true),
            "show" => self.expand(page_arg, false),
            "collapse" => self.collapse(),
            "dismiss" => self.dismiss_toast(),
            "page" => {
                if page_arg.is_some() {
                    self.expand(page_arg, true);
                }
            }
            "launcher" => {
                self.open_overlay("launcher");
                if !rest.is_empty() {
                    self.launcher.set_query(rest);
                    self.push_launcher();
                    self.push_island();
                }
            }
            "wallpaper" => {
                if arg1 == "online" || arg1 == "local" {
                    self.walls.set_tab(arg1);
                }
                self.open_overlay("wallpaper");
            }
            "wallsearch" => {
                self.walls.prepare_search(rest);
                self.open_overlay("wallpaper");
                self.load_online_wallpapers(true);
            }
            "settings" => self.open_settings(if arg1.is_empty() { None } else { Some(arg1) }),
            "settings-search" => {
                self.open_settings(None);
                qt::emit_settings_search(&rest);
            }
            "closesettings" => {
                self.windows.close_settings();
                self.push_windows();
            }
            // Close the setup wizard without marking setup as done (like its "Skip" button would).
            "closesetup" => {
                self.windows.close_wizard();
                self.push_windows();
            }
            "setup" => self.open_wizard(arg1.parse::<i32>().unwrap_or(0)),
            "caffeine" => {
                let on = match arg1 {
                    "on" | "1" | "true" => true,
                    "off" | "0" | "false" => false,
                    _ => !self.toggles.caffeine(),
                };
                self.set_caffeine(on);
            }
            "timer" => match arg1 {
                "toggle" => self.toggle_timer_pause(),
                "focus" => self.start_focus_session(),
                "skip" => {
                    if self.timer.in_session() {
                        self.advance_focus(true);
                    }
                }
                // ends the running phase now, as if its countdown had run out (chime + toast)
                "next" => {
                    if self.timer.in_session() {
                        self.advance_focus(false);
                    }
                }
                "cancel" => self.cancel_timer(),
                other => {
                    if let Ok(secs) = other.parse::<f64>() {
                        self.start_timer_secs(secs);
                    }
                }
            },
            "todo" => {
                if !rest.trim().is_empty() {
                    self.dispatch_qml_action("todo:add", Value::String(rest));
                }
            }
            "todotoggle" => {
                if let Ok(idx) = arg1.parse::<i64>() {
                    self.dispatch_qml_action("todo:toggle", Value::from(idx));
                }
            }
            "todoclear" => self.dispatch_qml_action("todo:clearDone", Value::Null),
            "shelf" => {
                if arg1 == "clear" {
                    self.clear_shelf();
                } else if parts.len() > 1 {
                    self.add_shelf_paths(&parts[1..]);
                }
            }
            "ai" => match arg1 {
                "new" => self.dispatch_qml_action("ai:newChat", Value::Null),
                "send" if parts.len() > 2 => {
                    let msg = parts[2..].join(" ");
                    self.expand(Some("ai"), true);
                    self.dispatch_qml_action("ai:send", Value::String(msg));
                }
                "attach" if parts.len() > 2 => {
                    for f in &parts[2..] {
                        if let Some(saved) = save_image_file(f) {
                            self.ai.attach_unlimited(saved);
                        }
                    }
                    self.expand(Some("ai"), true);
                    self.push_ai();
                }
                _ => self.expand(Some("ai"), true),
            },
            "game" => {
                self.expand(Some("games"), true);
                if !arg1.is_empty() {
                    self.games.open_game(arg1, &self.sink, &mut self.store.s, Instant::now());
                    self.push_games();
                    self.push_island();
                }
            }
            // Run a game action as the UI would, e.g. `gameact blocks:drop`, `gameact merge:move:1`,
            // `gameact mines:cell:40 [right]`, `gameact sd:pad:5`.
            "gameact" => {
                if !arg1.is_empty() {
                    let right = parts.get(2).map(|s| s == "right").unwrap_or(false);
                    self.dispatch_qml_action("game:action", serde_json::json!({ "id": arg1, "right": right }));
                }
            }
            "theme" => {
                if !arg1.is_empty() {
                    self.store.s.palette = arg1.to_string();
                    self.store.save_settings();
                    self.push_theme();
                    self.push_settings();
                }
            }
            // `set <Field> <value>` (settings.json name) or `set <section:key> <value>` (config file name)
            "set" => {
                if parts.len() >= 3 {
                    let val = parts[2..].join(" ");
                    // one animation moment: its whole line (`set animations:bump off`)
                    if let Some(name) = arg1.to_ascii_lowercase().strip_prefix("animations:") {
                        let s = &mut self.store.s;
                        match crate::motion::set_line(&mut s.animations, &s.curves, name, &val) {
                            Ok(()) => {
                                self.store.save_settings();
                                self.push_theme();
                                self.push_settings();
                            }
                            Err(e) => log_write(&format!("ipc set {}: {}", arg1, e)),
                        }
                        return;
                    }
                    let (field, val) = match crate::config::settings_field(arg1, &val) {
                        Some(Ok(fv)) => fv,
                        Some(Err(e)) => {
                            log_write(&format!("ipc set {}: {}", arg1, e));
                            return;
                        }
                        None => (arg1.to_string(), val),
                    };
                    if self.store.s.set_by_name(&field, &val) {
                        self.store.save_settings();
                        let changed = [field.to_ascii_lowercase()];
                        self.after_settings_changed(&changed, Instant::now());
                    }
                }
            }
            // `config` reloads the config file now; `config open` opens it in an editor
            "config" => match arg1 {
                "open" | "edit" => self.open_config_file(),
                _ => self.reload_config(),
            },
            "event" => {
                let title = if arg1.is_empty() { crate::app_info::APP_NAME } else { arg1 };
                let sub = parts.get(2).cloned().unwrap_or_default();
                let note = ToastEvent::system("ipc-event", PRI_SYSTEM, self.store.s.system_ms.max(1500) as u64)
                    .queueable()
                    .glyph("\u{E7E7}")
                    .accent(self.accent())
                    .title(title)
                    .subtitle(sub);
                self.post_toast(note);
            }
            // `snap <dir> [prefix]`: README screenshots of every visible window, alpha kept.
            // Only with FLUX_DEBUG=1, so a normal install never writes files on request.
            "snap" => {
                if crate::app_info::debug_enabled() && !arg1.is_empty() {
                    let prefix = parts.get(2).map(|s| s.as_str()).unwrap_or("");
                    qt::snap(arg1, prefix);
                }
            }
            // `record <dir> [seconds]`: video frames of the island window (README / promo clips), alpha
            // kept, for 10 s by default (at most 120). FLUX_DEBUG=1 only, like `snap`.
            "record" => {
                if crate::app_info::debug_enabled() && !arg1.is_empty() {
                    let secs = parts.get(2).and_then(|s| s.parse::<f64>().ok()).unwrap_or(10.0).clamp(0.5, 120.0);
                    qt::record(arg1, secs);
                }
            }
            // `run <name>`: one of your commands (config file)
            "run" => {
                if !self.run_user_command(arg1) {
                    log_write(&format!("ipc run: no command named `{}`", arg1));
                }
            }
            "welcome" => self.preview_welcome(),
            "party" => self.trigger_party(),
            "simulate" => self.simulate_event(arg1),
            "fs" => {
                self.presence.set_override(match arg1 {
                    "on" => Some(true),
                    "off" => Some(false),
                    _ => None,
                });
                self.update_topology();
            }
            "minipeek" => {
                let until = (arg1 != "off").then(|| Instant::now() + Duration::from_secs(4));
                self.presence.hold_peek(until);
            }
            "miniping" => qt::emit_mini_ping(&self.accent()),
            "winkey" => {
                if !arg1.is_empty() {
                    self.run_winkey(arg1);
                }
            }
            "update" => {
                if let Some(u) = &self.svc.updater {
                    if arg1 == "install" {
                        u.install_async();
                    } else {
                        u.check_async(true);
                    }
                }
            }
            "quit" => self.quit(),
            _ => {}
        }
    }

    /// `--ipc simulate <kind>`: a sample toast of each kind (motion checks, screenshots).
    pub(crate) fn simulate_event(&mut self, kind: &str) {
        let t = self.tokens();
        let ev = match kind {
            "volume" => return self.show_volume_osd(0.68, false),
            "brightness" => return self.show_brightness_osd(75),
            "charging" => ToastEvent::new("power", "charging", PRI_CHARGING, 3200)
                .glyph("\u{E945}")
                .accent(t.green.to_qml())
                .title("Charging")
                .value(0.72, "72%"),
            "track" => ToastEvent::new("track", "track", PRI_TRACK, 3000)
                .glyph("\u{E8D6}")
                .accent(t.accent.to_qml())
                .title("Midnight City")
                .subtitle("M83")
                .on_click(ToastAction::OpenPage("media")),
            "urgent" => ToastEvent::system("sim-urgent", PRI_URGENT, 0)
                .queueable()
                .glyph("\u{E850}")
                .accent(t.red.to_qml())
                .title("Battery critical · 8%")
                .subtitle("Plug in your charger now"),
            "notify" => ToastEvent::new("app:sim", "notify", PRI_NOTIFICATION, 5000)
                .queueable()
                .glyph("\u{EA8F}")
                .accent(t.accent.to_qml())
                .title("Alex")
                .body("Are we still on for coffee at 4?")
                .app_name("Discord"),
            "drop" => ToastEvent::new("drop", "drop", PRI_DROP, 2800)
                .glyph("\u{E896}")
                .accent(t.accent.to_qml())
                .title("Drop to add to Shelf"),
            _ => return self.show_volume_osd(0.5, false),
        };
        self.post_toast(ev);
    }
}
