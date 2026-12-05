//! AI chat page.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn act_ai(&mut self, action: &str, payload: Value, now: Instant) {
        match action {
            // ================================================================
            // AI Chat
            // ================================================================
            "ai:setProvider" => {
                let p = val_str(&payload);
                if ["claude", "gemini", "gpt"].contains(&p.as_str()) {
                    self.store.s.ai_provider = p.clone();
                    self.store.save_settings();
                    self.ai_error.clear();
                    if let Some(ai) = &self.ai {
                        ai.fetch_models(&p, &self.store.s);
                    }
                    self.push_ai();
                    self.push_settings();
                }
            }
            "ai:cycleMethod" => {
                self.store.s.ai_method = match self.store.s.ai_method.as_str() {
                    "auto" => "cli".into(),
                    "cli" => "key".into(),
                    _ => "auto".into(),
                };
                self.store.save_settings();
                let p = self.store.s.ai_provider.clone();
                if let Some(ai) = &self.ai {
                    ai.fetch_models(&p, &self.store.s);
                }
                self.push_ai();
                self.push_settings();
            }
            "ai:setMethod" => {
                let m = val_str(&payload);
                if ["auto", "cli", "key"].contains(&m.as_str()) {
                    self.store.s.ai_method = m;
                    self.store.save_settings();
                    let p = self.store.s.ai_provider.clone();
                    if let Some(ai) = &self.ai {
                        ai.fetch_models(&p, &self.store.s);
                    }
                    self.push_ai();
                    self.push_settings();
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
            "ai:fetchModels" => {
                let p = self.store.s.ai_provider.clone();
                if let Some(ai) = &self.ai {
                    ai.fetch_models(&p, &self.store.s);
                }
            }
            "ai:fetchUsage" => {
                let p = self.store.s.ai_provider.clone();
                if let Some(ai) = &self.ai {
                    ai.fetch_usage(&p, &self.store.s);
                }
            }
            "ai:toggleBig" => {
                self.ai_big = !self.ai_big;
                self.push_island();
            }
            "ai:newChat" => {
                self.ai_thinking = false;
                self.ai_stream_buf.clear();
                self.ai_error.clear();
                self.ai_pending_images.clear();
                if let Some(ai) = &mut self.ai {
                    ai.new_chat();
                }
                self.push_ai();
            }
            "ai:send" => {
                let text = val_str(&payload).trim().to_string();
                if text.is_empty() && self.ai_pending_images.is_empty() {
                    return;
                }
                self.ai_error.clear();
                self.ai_stream_buf.clear();
                self.ai_thinking = true;
                let imgs = std::mem::take(&mut self.ai_pending_images);
                if let Some(ai) = &mut self.ai {
                    ai.send(text, imgs, &self.store.s);
                }
                self.push_ai();
            }
            "ai:cancel" => {
                if let Some(ai) = &mut self.ai {
                    ai.cancel();
                }
                self.ai_thinking = false;
                self.ai_stream_buf.clear();
                self.push_ai();
            }
            "ai:signIn" => {
                let mut p = val_str(&payload);
                if p.is_empty() {
                    p = self.store.s.ai_provider.clone();
                }
                if self.store.s.ai_method == "key" {
                    self.open_settings(Some("ai"));
                } else if let Some(ai) = &self.ai {
                    ai.sign_in(&p, &self.store.s);
                }
            }
            "ai:updateCli" => {
                let p = val_str(&payload);
                if let Some(ai) = &self.ai {
                    ai.update_cli(&p, &self.store.s);
                }
            }
            "ai:setApiKey" => {
                let prov = payload
                    .get("provider")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let key = payload
                    .get("key")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if ["claude", "gemini", "gpt"].contains(&prov.as_str()) {
                    if key.is_empty() {
                        self.store.s.ai_keys.remove(&prov);
                    } else {
                        self.store.s.ai_keys.insert(prov.clone(), protect(&key));
                    }
                    self.store.save_settings();
                    if let Some(ai) = &self.ai {
                        ai.refresh_status(&self.store.s);
                    }
                    self.push_ai();
                    self.push_settings();
                }
            }
            "ai:pickImages" => {
                let files = pick_images_dialog(self.island_hwnd);
                for f in files {
                    if self.ai_pending_images.len() >= 6 {
                        break;
                    }
                    if let Some(saved) = save_image_file(&f) {
                        self.ai_pending_images.push(saved);
                    }
                }
                self.push_ai();
            }
            "ai:removeImage" => {
                let idx = val_i64(&payload, -1) as usize;
                if idx < self.ai_pending_images.len() {
                    self.ai_pending_images.remove(idx);
                    self.push_ai();
                }
            }
            "ai:checkStatus" => {
                if self.ai_status_checking {
                    return;
                }
                if let Some(ai) = &self.ai {
                    // the probes run each CLI and can take a few seconds: show that it's working
                    self.ai_status_checking = true;
                    self.push_ai();
                    ai.refresh_status(&self.store.s);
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
}
