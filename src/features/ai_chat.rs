//! The AI page: the chat service, the reply being streamed, the models / usage caches, images
//! waiting to be sent, and the AI slice.
//!
//! Owns all of it, the `AiService` included. Provider, method, model and keys are settings: they
//! come in as `&AppSettings` (changing them is the caller's, which then asks for fresh models).

use crate::ai::{
    brand_color, cli_name, friendly_model_name, key_for, key_hint, provider_label, reset_text,
    static_models, AiService, AiStatus, UsageInfo, AI_PROVIDERS,
};
use crate::markdown::{markdown_to_json, MdStyle};
use crate::services::EventSink;
use crate::store::AppSettings;
use crate::theme::ThemeTokens;
use chrono::Local;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// At most this many images wait to be sent with the next message.
pub const MAX_PENDING_IMAGES: usize = 6;

pub struct AiChat {
    svc: Option<AiService>,
    /// the big (taller, wider) layout of the page
    big: bool,
    /// a reply was asked for and nothing has streamed back yet
    thinking: bool,
    /// "Check status again" in Settings: true while the CLI probes run, then when they finished
    status_checking: bool,
    status_checked_at: String,
    stream_buf: String,
    last_stream_push: Instant,
    models: HashMap<String, Vec<(String, String)>>,
    usage: HashMap<String, UsageInfo>,
    pending_images: Vec<String>,
    error: String,
}

impl AiChat {
    pub fn new(now: Instant) -> Self {
        Self {
            svc: None,
            big: false,
            thinking: false,
            status_checking: false,
            status_checked_at: String::new(),
            stream_buf: String::new(),
            last_stream_push: now,
            models: HashMap::new(),
            usage: HashMap::new(),
            pending_images: Vec::new(),
            error: String::new(),
        }
    }

    /// Starts the chat service (once the app is up).
    pub fn start(&mut self, sink: EventSink, s: &AppSettings) {
        self.svc = Some(AiService::new(sink, s));
    }

    pub fn big(&self) -> bool {
        self.big
    }

    pub fn toggle_big(&mut self) {
        self.big = !self.big;
    }

    pub fn clear_error(&mut self) {
        self.error.clear();
    }

    /// The page opened: fetch the provider's models if they were never fetched.
    pub fn ensure_models(&self, s: &AppSettings) {
        if let Some(ai) = &self.svc {
            if !self.models.contains_key(&s.ai_provider) {
                ai.fetch_models(&s.ai_provider, s);
            }
        }
    }

    pub fn fetch_models(&self, provider: &str, s: &AppSettings) {
        if let Some(ai) = &self.svc {
            ai.fetch_models(provider, s);
        }
    }

    pub fn fetch_usage(&self, provider: &str, s: &AppSettings) {
        if let Some(ai) = &self.svc {
            ai.fetch_usage(provider, s);
        }
    }

    pub fn sign_in(&self, provider: &str, s: &AppSettings) {
        if let Some(ai) = &self.svc {
            ai.sign_in(provider, s);
        }
    }

    pub fn update_cli(&self, provider: &str, s: &AppSettings) {
        if let Some(ai) = &self.svc {
            ai.update_cli(provider, s);
        }
    }

    pub fn refresh_status(&self, s: &AppSettings) {
        if let Some(ai) = &self.svc {
            ai.refresh_status(s);
        }
    }

    /// Settings → "Check status again": probes every CLI (a few seconds). False when a check is
    /// already running or there is no service.
    pub fn begin_status_check(&mut self, s: &AppSettings) -> bool {
        if self.status_checking {
            return false;
        }
        let Some(ai) = &self.svc else { return false };
        // the probes run each CLI and can take a few seconds: show that it's working
        self.status_checking = true;
        ai.refresh_status(s);
        true
    }

    pub fn new_chat(&mut self) {
        self.thinking = false;
        self.stream_buf.clear();
        self.error.clear();
        self.pending_images.clear();
        if let Some(ai) = &mut self.svc {
            ai.new_chat();
        }
    }

    /// Sends a message with the waiting images. False when there is nothing to send.
    pub fn send(&mut self, text: String, s: &AppSettings) -> bool {
        if text.is_empty() && self.pending_images.is_empty() {
            return false;
        }
        self.error.clear();
        self.stream_buf.clear();
        self.thinking = true;
        let imgs = std::mem::take(&mut self.pending_images);
        if let Some(ai) = &mut self.svc {
            ai.send(text, imgs, s);
        }
        true
    }

    pub fn cancel(&mut self) {
        if let Some(ai) = &mut self.svc {
            ai.cancel();
        }
        self.thinking = false;
        self.stream_buf.clear();
    }

    /// Escape on the page: stops a reply that is coming in. False when none is.
    pub fn cancel_if_busy(&mut self) -> bool {
        match &mut self.svc {
            Some(ai) if ai.busy => {
                ai.cancel();
                self.thinking = false;
                self.stream_buf.clear();
                true
            }
            _ => false,
        }
    }

    /// Adds images (already copied into the app's image folder) to the next message, up to the
    /// limit; `save` copies a picked file and returns where it went.
    pub fn attach(&mut self, files: impl IntoIterator<Item = String>, save: impl Fn(&str) -> Option<String>) {
        for f in files {
            if self.pending_images.len() >= MAX_PENDING_IMAGES {
                break;
            }
            if let Some(saved) = save(&f) {
                self.pending_images.push(saved);
            }
        }
    }

    /// `--ipc ai attach`: no limit (scripts know what they send).
    pub fn attach_unlimited(&mut self, saved: String) {
        self.pending_images.push(saved);
    }

    pub fn remove_image(&mut self, idx: usize) -> bool {
        if idx < self.pending_images.len() {
            self.pending_images.remove(idx);
            return true;
        }
        false
    }

    // --- events from the service ---

    pub fn on_status(&mut self, map: HashMap<String, AiStatus>) {
        if let Some(ai) = &mut self.svc {
            ai.statuses = map;
        }
        if self.status_checking {
            self.status_checking = false;
            self.status_checked_at = Local::now().format("%H:%M:%S").to_string();
        }
    }

    pub fn on_thinking(&mut self) {
        self.thinking = true;
    }

    /// A piece of the reply. True when the page should be re-sent (at most ~15×/s while it streams).
    pub fn on_delta(&mut self, delta: &str, now: Instant) -> bool {
        self.thinking = false;
        self.stream_buf.push_str(delta);
        if now.saturating_duration_since(self.last_stream_push) >= Duration::from_millis(65) {
            self.last_stream_push = now;
            return true;
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    pub fn on_done(
        &mut self,
        provider: String,
        model: String,
        method: String,
        reply: String,
        blocks: Option<Vec<Map<String, Value>>>,
        new_session: Option<String>,
        err: Option<String>,
        action: &str,
    ) {
        self.thinking = false;
        self.stream_buf.clear();
        self.error = if action == "cancelled" { String::new() } else { err.clone().unwrap_or_default() };
        if let Some(ai) = &mut self.svc {
            ai.complete_turn(provider, model, method, reply, blocks, new_session, &err);
        }
    }

    pub fn on_models(&mut self, provider: String, models: Vec<(String, String)>) {
        self.models.insert(provider, models);
    }

    pub fn on_usage(&mut self, provider: String, usage: UsageInfo) {
        self.usage.insert(provider, usage);
    }

    /// The AI slice.
    pub fn slice(&self, s: &AppSettings, t: &ThemeTokens) -> Value {
        let md_style = MdStyle {
            accent: &t.accent.to_qml(),
            code_bg: &t.raised.to_qml(),
            muted: &t.text2.to_qml(),
            mono_font: "JetBrainsMono Nerd Font",
        };
        let prov = s.ai_provider.as_str();
        let Some(ai_svc) = &self.svc else {
            return json!({ "ready": false });
        };

        let eff_method = ai_svc.method_for(prov, s);
        let method_chip = match s.ai_method.as_str() {
            "cli" => "Browser".to_string(),
            "key" => "Key".to_string(),
            _ => {
                if eff_method == "cli" {
                    "Auto · Browser".to_string()
                } else {
                    "Auto · Key".to_string()
                }
            }
        };
        let cur_model = ai_svc.model_for(prov, s);
        let cur_friendly = friendly_model_name(prov, &cur_model);

        let models_raw = self.models.get(prov).cloned().unwrap_or_else(|| static_models(prov));
        let models_json: Vec<Value> = models_raw
            .into_iter()
            .map(|(id, label)| json!({ "id": id, "label": label, "selected": id == cur_model }))
            .collect();

        let mut prov_statuses = serde_json::Map::new();
        for &p in AI_PROVIDERS {
            let st = ai_svc.get_status(p, s);
            let status_line = format!(
                "{} CLI {} · {} · {}",
                cli_name(p),
                if st.cli { "installed" } else { "not installed" },
                if st.signed_in { "signed in" } else { "not signed in" },
                if st.key { "API key saved" } else { "no API key" }
            );
            prov_statuses.insert(
                p.to_string(),
                json!({
                    "cli": st.cli,
                    "signedIn": st.signed_in,
                    "key": st.key,
                    "cliName": cli_name(p),
                    "keyHint": key_hint(p),
                    "brand": brand_color(p).to_qml(),
                    "label": provider_label(p),
                    "statusLine": status_line,
                    "hasSavedKey": !key_for(p, s).is_empty(),
                }),
            );
        }

        let msgs_json: Vec<Value> = ai_svc
            .chat
            .messages
            .iter()
            .map(|m| {
                let imgs: Vec<String> = m
                    .live_images()
                    .into_iter()
                    .map(|p| format!("file:///{}", p.replace('\\', "/")))
                    .collect();
                let blocks = if m.role == "assistant" {
                    markdown_to_json(&m.content, &md_style)
                } else {
                    Value::Array(Vec::new())
                };
                json!({
                    "role": m.role,
                    "content": m.content,
                    "images": imgs,
                    "provider": m.provider,
                    "providerLabel": provider_label(&m.provider),
                    "brandColor": brand_color(&m.provider).to_qml(),
                    "modelLabel": friendly_model_name(&m.provider, &m.model),
                    "blocks": blocks,
                })
            })
            .collect();

        let stream_blocks = if ai_svc.busy && !self.stream_buf.is_empty() {
            markdown_to_json(&self.stream_buf, &md_style)
        } else {
            Value::Array(Vec::new())
        };

        let usage_json = if let Some(u) = self.usage.get(prov) {
            let wins: Vec<Value> = u
                .windows
                .iter()
                .map(|w| {
                    json!({
                        "label": w.label,
                        "detail": w.detail,
                        "percent": w.percent.round() as i32,
                        "warn": w.percent >= 80.0,
                        "resetText": reset_text(w.resets_at),
                    })
                })
                .collect();
            let high_warn = u.windows.iter().any(|w| w.percent >= 80.0);
            json!({
                "loaded": true,
                "plan": u.plan,
                "note": u.note,
                "url": u.url,
                "windows": wins,
                "highWarn": high_warn,
            })
        } else {
            json!({ "loaded": false, "windows": [], "highWarn": false })
        };

        let cur_st = ai_svc.get_status(prov, s);
        let configured = cur_st.signed_in || cur_st.key;
        let pending_imgs: Vec<Value> = self
            .pending_images
            .iter()
            .enumerate()
            .map(|(i, p)| {
                json!({
                    "idx": i,
                    "path": p,
                    "url": format!("file:///{}", p.replace('\\', "/")),
                })
            })
            .collect();

        json!({
            "ready": true,
            "provider": prov,
            "providerLabel": provider_label(prov),
            "brandColor": brand_color(prov).to_qml(),
            "method": s.ai_method,
            "methodChip": method_chip,
            "effort": s.effort,
            "model": cur_model,
            "modelLabel": cur_friendly,
            "models": models_json,
            "statuses": prov_statuses,
            "statusChecking": self.status_checking,
            "statusCheckedAt": self.status_checked_at,
            "configured": configured,
            "cliInstalled": cur_st.cli,
            "busy": ai_svc.busy,
            "thinking": self.thinking,
            "streamText": self.stream_buf,
            "streamBlocks": stream_blocks,
            "messages": msgs_json,
            "pendingImages": pending_imgs,
            "usage": usage_json,
            "error": self.error,
            "userName": s.user_name,
        })
    }
}
