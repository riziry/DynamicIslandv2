//! Launcher overlay (app search, commands, web search).

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn act_launcher(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            // ================================================================
            // Launcher
            // ================================================================
            "launcher:query" => {
                self.launcher_query = val_str(&payload);
                self.launcher_sel = 0;
                self.push_launcher();
                self.push_island();
            }
            "launcher:moveSel" => {
                let delta = val_i64(&payload, 0) as isize;
                let n = self.launcher_results.len() as isize;
                if n > 0 {
                    self.launcher_sel =
                        (((self.launcher_sel as isize + delta) % n + n) % n) as usize;
                    self.push_launcher();
                }
            }
            "launcher:setSel" => {
                let idx = val_i64(&payload, 0) as usize;
                if idx < self.launcher_results.len() && idx != self.launcher_sel {
                    self.launcher_sel = idx;
                    self.push_launcher();
                }
            }
            "launcher:exec" => {
                let idx = if payload.is_null() || payload == Value::Object(Default::default()) {
                    self.launcher_sel
                } else {
                    val_i64(&payload, self.launcher_sel as i64) as usize
                };
                if let Some(res) = self.launcher_results.get(idx).cloned() {
                    self.execute_launch_action(res.action);
                }
            }
            "launcher:openApp" => {
                let path = val_str(&payload);
                if !path.is_empty() {
                    launch_app_entry(&path, &mut self.store.s);
                    self.store.save_settings();
                    self.collapse();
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
            LaunchAction::RunCmd(cmd) => {
                run_terminal_cmd(&cmd);
                self.collapse();
            }
            LaunchAction::CopyCalc(ans) => {
                self.suppress_clip_until = Instant::now() + Duration::from_millis(1200);
                copy_utf16_clipboard(&ans);
                self.collapse();
            }
            LaunchAction::OpenSettings => {
                self.collapse();
                self.open_settings(None);
            }
            LaunchAction::OpenWallpaper => {
                self.open_overlay("wallpaper");
            }
            LaunchAction::OpenPage(p) => {
                self.expand(Some(p), true);
            }
            LaunchAction::StartTimerMins(mins) => {
                self.start_timer_secs((mins as f64) * 60.0);
                self.expand(Some("timer"), true);
            }
        }
    }

}
