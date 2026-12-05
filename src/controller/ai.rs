//! The AI slice (chat, providers, models, usage).

use super::*;

impl AppController {
    pub fn push_ai(&self) {
        let s = &self.store.s;
        let t = self.tokens();
        let md_style = MdStyle {
            accent: &t.accent.to_qml(),
            code_bg: &t.raised.to_qml(),
            muted: &t.text2.to_qml(),
            mono_font: "JetBrainsMono Nerd Font",
        };

        let prov = s.ai_provider.as_str();
        let Some(ai_svc) = &self.ai else {
            qt::set_slice(SliceId::Ai, &json!({ "ready": false }));
            return;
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

        let models_raw = self
            .ai_models_cache
            .get(prov)
            .cloned()
            .unwrap_or_else(|| static_models(prov));
        let models_json: Vec<Value> = models_raw
            .into_iter()
            .map(|(id, label)| {
                json!({
                    "id": id,
                    "label": label,
                    "selected": id == cur_model,
                })
            })
            .collect();

        let mut prov_statuses = serde_json::Map::new();
        for &p in AI_PROVIDERS {
            let st = ai_svc.get_status(p, s);
            let status_line = format!(
                "{} CLI {} · {} · {}",
                cli_name(p),
                if st.cli { "installed" } else { "not installed" },
                if st.signed_in {
                    "signed in"
                } else {
                    "not signed in"
                },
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

        let stream_blocks = if ai_svc.busy && !self.ai_stream_buf.is_empty() {
            markdown_to_json(&self.ai_stream_buf, &md_style)
        } else {
            Value::Array(Vec::new())
        };

        let usage_json = if let Some(u) = self.ai_usage_cache.get(prov) {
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
            .ai_pending_images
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

        qt::set_slice(
            SliceId::Ai,
            &json!({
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
                "statusChecking": self.ai_status_checking,
                "statusCheckedAt": self.ai_status_checked_at,
                "configured": configured,
                "cliInstalled": cur_st.cli,
                "busy": ai_svc.busy,
                "thinking": self.ai_thinking,
                "streamText": self.ai_stream_buf,
                "streamBlocks": stream_blocks,
                "messages": msgs_json,
                "pendingImages": pending_imgs,
                "usage": usage_json,
                "error": self.ai_error,
                "userName": s.user_name,
            }),
        );
    }

}
