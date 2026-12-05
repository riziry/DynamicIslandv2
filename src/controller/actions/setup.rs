//! Setup wizard and updater.

use super::*;
use crate::app_info::log_write;
use crate::installer;
use crate::store::set_startup;

impl AppController {
    pub(super) fn act_setup(&mut self, action: &str, payload: Value) {
        match action {
            "wizard:open" => {
                let step = val_i64(&payload, 0) as i32;
                self.open_wizard(step);
            }
            "wizard:setStep" => {
                self.windows.set_wizard_step(val_i64(&payload, 0) as i32);
                self.push_windows();
            }
            "wizard:install" => {
                let flag = |k: &str, d: bool| payload.get(k).and_then(|v| v.as_bool()).unwrap_or(d);
                let (do_inst, desk, start_win) = (flag("doInstall", false), flag("desktop", false), flag("startup", true));
                if do_inst && !installer::running_installed() {
                    if let Err(e) = installer::install(desk) {
                        log_write(&format!("wizard install error: {}", e));
                    } else {
                        set_startup(start_win, Some(&installer::installed_exe()));
                    }
                } else {
                    set_startup(start_win, None);
                }
                self.windows.set_wizard_step(2);
                self.push_windows();
                self.push_settings();
            }
            "wizard:finish" => {
                let completed = val_bool(&payload, false);
                self.store.s.setup_done = true;
                self.store.save_settings();
                self.windows.close_wizard();
                self.push_windows();
                if completed {
                    self.expand(Some("home"), true);
                }
            }
            "updater:check" => {
                if let Some(u) = &self.svc.updater {
                    u.check_async(false);
                }
            }
            "updater:install" => {
                if let Some(u) = &self.svc.updater {
                    u.install_async();
                }
            }
            _ => {}
        }
    }

    pub fn open_wizard(&mut self, step: i32) {
        self.windows.open_wizard(step);
        self.push_windows();
    }
}
