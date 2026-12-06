//! Launcher overlay (app search, commands, web search).

use super::*;
use crate::launcher::{launch_app_entry, run_terminal_cmd, shell_open, LaunchAction};

impl AppController {
    pub(super) fn act_launcher(&mut self, action: &str, payload: Value) {
        match action {
            "launcher:query" => {
                self.launcher.set_query(val_str(&payload));
                self.push_launcher();
                self.push_island();
            }
            "launcher:moveSel" => {
                if self.launcher.move_sel(val_i64(&payload, 0) as isize) {
                    self.push_launcher();
                }
            }
            "launcher:setSel" => {
                if self.launcher.set_sel(val_i64(&payload, 0) as usize) {
                    self.push_launcher();
                }
            }
            "launcher:exec" => {
                let sel = self.launcher.selected();
                let idx = if payload.is_null() || payload == Value::Object(Default::default()) {
                    sel
                } else {
                    val_i64(&payload, sel as i64) as usize
                };
                if let Some(res) = self.launcher.result(idx) {
                    self.execute_launch_action(res.action);
                }
            }
            "launcher:openApp" => {
                let path = val_str(&payload);
                if !path.is_empty() {
                    self.execute_launch_action(LaunchAction::OpenApp { name: String::new(), path });
                }
            }
            _ => {}
        }
    }

    pub(crate) fn execute_launch_action(&mut self, act: LaunchAction) {
        match act {
            LaunchAction::OpenApp { name: _, path } => {
                launch_app_entry(&path, &mut self.store.s);
                self.store.save_settings();
                self.collapse();
            }
            LaunchAction::OpenUrl(url) => {
                shell_open(&url);
                self.collapse();
            }
            LaunchAction::OpenFile(path) => {
                shell_open(&path);
                self.collapse();
            }
            LaunchAction::RunCommand(name) => {
                self.collapse();
                self.run_user_command(&name);
            }
            LaunchAction::RunCmd(cmd) => {
                run_terminal_cmd(&cmd);
                self.collapse();
            }
            LaunchAction::CopyCalc(ans) => {
                self.clip.suppress(Instant::now(), 1200);
                copy_utf16_clipboard(&ans);
                self.collapse();
            }
            LaunchAction::OpenSettings => {
                self.collapse();
                self.open_settings(None);
            }
            LaunchAction::OpenWallpaper => self.open_overlay("wallpaper"),
            LaunchAction::OpenPage(p) => self.expand(Some(p), true),
            LaunchAction::StartTimerSecs(secs) => {
                self.start_timer_secs(secs as f64);
                self.expand(Some("timer"), true);
            }
        }
    }
}
