//! Setup wizard and updater.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn act_setup(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            // ================================================================
            // Setup Wizard & Updater
            // ================================================================
            "wizard:open" => {
                let step = val_i64(&payload, 0) as i32;
                self.open_wizard(step);
            }
            "wizard:setStep" => {
                self.wizard_step = val_i64(&payload, 0).clamp(0, 7) as i32;
                self.push_windows();
            }
            "wizard:install" => {
                let do_inst = payload
                    .get("doInstall")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let desk = payload
                    .get("desktop")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let start_win = payload
                    .get("startup")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                if do_inst && !installer::running_installed() {
                    if let Err(e) = installer::install(desk) {
                        log_write(&format!("wizard install error: {}", e));
                    } else {
                        set_startup(start_win, Some(&installer::installed_exe()));
                    }
                } else {
                    set_startup(start_win, None);
                }
                self.wizard_step = 2;
                self.push_windows();
                self.push_settings();
            }
            "wizard:finish" => {
                let completed = val_bool(&payload, false);
                self.store.s.setup_done = true;
                self.store.save_settings();
                self.wizard_open = false;
                self.push_windows();
                if completed {
                    self.expand(Some("home"), true);
                }
            }
            "updater:check" => {
                if let Some(u) = &self.updater {
                    u.check_async(false);
                }
            }
            "updater:install" => {
                if let Some(u) = &self.updater {
                    u.install_async();
                }
            }
            _ => {}
        }
    }

    pub fn open_wizard(&mut self, step: i32) {
        self.settings_open = false;
        self.wizard_open = true;
        self.wizard_step = step.clamp(0, 7);
        self.push_windows();
    }

}
