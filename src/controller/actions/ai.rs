//! AI chat page.

use super::*;
use crate::ai::save_image_file;
use crate::dragdrop::pick_images_dialog;
use crate::launcher::shell_open;
use crate::store::protect;

const PROVIDERS: [&str; 3] = ["claude", "gemini", "gpt"];

impl AppController {
    pub(super) fn act_ai(&mut self, action: &str, payload: Value) {
        match action {
            "ai:setProvider" => {
                let p = val_str(&payload);
                if PROVIDERS.contains(&p.as_str()) {
                    self.store.s.ai_provider = p.clone();
                    self.store.save_settings();
                    self.ai.clear_error();
                    self.ai.fetch_models(&p, &self.store.s);
                    self.push_ai();
                    self.push_settings();
                }
            }
            "ai:cycleMethod" => {
                let next = match self.store.s.ai_method.as_str() {
                    "auto" => "cli",
                    "cli" => "key",
                    _ => "auto",
                };
                self.set_ai_method(next.to_string());
            }
            "ai:setMethod" => {
                let m = val_str(&payload);
                if ["auto", "cli", "key"].contains(&m.as_str()) {
                    self.set_ai_method(m);
                }
            }
            "ai:setModel" => {
                let m = val_str(&payload).trim().to_string();
                let p = self.store.s.ai_provider.clone();
                if m.is_empty() {
                    self.store.s.ai_models.remove(&p);
                } else {
                    self.store.s.ai_models.insert(p, m);
                }
                self.store.save_settings();
                self.push_ai();
            }
            "ai:fetchModels" => self.ai.fetch_models(&self.store.s.ai_provider, &self.store.s),
            "ai:fetchUsage" => self.ai.fetch_usage(&self.store.s.ai_provider, &self.store.s),
            "ai:toggleBig" => {
                self.ai.toggle_big();
                self.push_island();
            }
            "ai:newChat" => {
                self.ai.new_chat();
                self.push_ai();
            }
            "ai:send" => {
                let text = val_str(&payload).trim().to_string();
                if self.ai.send(text, &self.store.s) {
                    self.push_ai();
                }
            }
            "ai:cancel" => {
                self.ai.cancel();
                self.push_ai();
            }
            "ai:signIn" => {
                let mut p = val_str(&payload);
                if p.is_empty() {
                    p = self.store.s.ai_provider.clone();
                }
                if self.store.s.ai_method == "key" {
                    self.open_settings(Some("ai"));
                } else {
                    self.ai.sign_in(&p, &self.store.s);
                }
            }
            "ai:updateCli" => self.ai.update_cli(&val_str(&payload), &self.store.s),
            "ai:setApiKey" => {
                let prov = payload.get("provider").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let key = payload.get("key").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                if PROVIDERS.contains(&prov.as_str()) {
                    if key.is_empty() {
                        self.store.s.ai_keys.remove(&prov);
                    } else {
                        self.store.s.ai_keys.insert(prov.clone(), protect(&key));
                    }
                    self.store.save_settings();
                    self.ai.refresh_status(&self.store.s);
                    self.push_ai();
                    self.push_settings();
                }
            }
            "ai:pickImages" => {
                let files = pick_images_dialog(self.shell.island_hwnd);
                self.ai.attach(files, save_image_file);
                self.push_ai();
            }
            "ai:removeImage" => {
                let idx = val_i64(&payload, -1) as usize;
                if self.ai.remove_image(idx) {
                    self.push_ai();
                }
            }
            "ai:checkStatus" => {
                if self.ai.begin_status_check(&self.store.s) {
                    self.push_ai();
                }
            }
            "ai:openUrl" => {
                let u = val_str(&payload);
                if !u.is_empty() {
                    shell_open(&u);
                }
            }
            _ => {}
        }
    }

    /// "auto" | "cli" | "key": how the chat signs in (fresh models for it).
    fn set_ai_method(&mut self, m: String) {
        self.store.s.ai_method = m;
        self.store.save_settings();
        self.ai.fetch_models(&self.store.s.ai_provider, &self.store.s);
        self.push_ai();
        self.push_settings();
    }
}
