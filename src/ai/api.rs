//! Streaming chats over the providers' HTTP APIs (Server-Sent Events), and their rate limits.

use super::*;

// ============================================================================
// HTTP SSE Streaming (Claude, GPT, Gemini)
// ============================================================================

pub(super) fn image_turn_indices(history: &[AiMessage]) -> HashSet<usize> {
    history
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, m)| m.role == "user" && m.has_images())
        .take(4)
        .map(|(i, _)| i)
        .collect()
}

pub(super) fn mime_of(path: &str) -> &'static str {
    if path.to_ascii_lowercase().ends_with(".jpg") || path.to_ascii_lowercase().ends_with(".jpeg") {
        "image/jpeg"
    } else {
        "image/png"
    }
}

pub(super) fn b64_file(path: &str) -> String {
    fs::read(path)
        .map(|b| base64::engine::general_purpose::STANDARD.encode(b))
        .unwrap_or_default()
}

pub(super) fn text_or<'a>(s: &'a str, fallback: &'a str) -> &'a str {
    if s.trim().is_empty() {
        fallback
    } else {
        s
    }
}

pub(super) fn sse_post<F, H>(
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
    cancelled: &AtomicBool,
    mut on_headers: H,
    mut on_event: F,
) -> Result<(), (u16, String)>
where
    H: FnMut(&ureq::Response),
    F: FnMut(Value),
{
    let agent = http_agent_builder()
        .timeout_connect(Duration::from_secs(30))
        .timeout_read(Duration::from_secs(300))
        .user_agent(USER_AGENT)
        .build();
    let mut req = agent.post(url).set("Content-Type", "application/json");
    for &(k, v) in headers {
        req = req.set(k, v);
    }
    let body_str = serde_json::to_string(body).unwrap_or_default();
    match req.send_string(&body_str) {
        Ok(resp) => {
            on_headers(&resp);
            let reader = BufReader::new(resp.into_reader());
            for line_res in reader.lines() {
                if cancelled.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(line) = line_res else { break };
                if let Some(rest) = line.strip_prefix("data:") {
                    let payload = rest.trim();
                    if payload == "[DONE]" {
                        break;
                    }
                    if let Ok(val) = serde_json::from_str::<Value>(payload) {
                        on_event(val);
                    }
                }
            }
            Ok(())
        }
        Err(ureq::Error::Status(code, resp)) => {
            let raw = resp.into_string().unwrap_or_default();
            let mut msg = String::new();
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                let obj = if let Some(arr) = val.as_array() {
                    arr.first()
                } else {
                    Some(&val)
                };
                if let Some(m) = obj
                    .and_then(|o| o.get("error"))
                    .and_then(|e| e.get("message"))
                    .and_then(|s| s.as_str())
                {
                    msg = m.to_string();
                }
            }
            let formatted = if msg.is_empty() {
                format!("HTTP {}", code)
            } else {
                format!("HTTP {}: {}", code, msg)
            };
            Err((code, formatted))
        }
        Err(e) => Err((0, format!("Network error: {}", e))),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn chat_claude_key(
    key: &str,
    model: &str,
    effort: &str,
    sys: &str,
    history: &[AiMessage],
    cancelled: &AtomicBool,
    sink: &EventSink,
    key_limits: &Arc<Mutex<HashMap<String, UsageInfo>>>,
    reply: &mut String,
    err: &mut Option<String>,
    action: &mut String,
) -> Option<Vec<Map<String, Value>>> {
    let with_img = image_turn_indices(history);
    let msgs: Vec<Value> = history
        .iter()
        .enumerate()
        .map(|(idx, m)| {
            let content = if m.role == "assistant"
                && m.blocks.is_some()
                && m.provider == "claude"
                && m.model == model
            {
                json!(m.blocks)
            } else if with_img.contains(&idx) && m.has_images() {
                let mut parts: Vec<Value> = m
                    .live_images()
                    .into_iter()
                    .map(|f| {
                        json!({
                            "type": "image",
                            "source": {
                                "type": "base64",
                                "media_type": mime_of(&f),
                                "data": b64_file(&f),
                            }
                        })
                    })
                    .collect();
                if !m.content.trim().is_empty() {
                    parts.push(json!({ "type": "text", "text": m.content }));
                }
                Value::Array(parts)
            } else if m.images.is_some() {
                Value::String(text_or(&m.content, "[image]").to_string())
            } else {
                Value::String(m.content.clone())
            };
            json!({ "role": m.role, "content": content })
        })
        .collect();

    let fb = matches!(
        model,
        "claude-opus-5-5" | "claude-sonnet-5-5" | "claude-fable-5-1" | "claude-opus-5"
    );
    let has_effort = matches!(
        model,
        "claude-opus-5-5"
            | "claude-sonnet-5-5"
            | "claude-haiku-5-5"
            | "claude-fable-5-1"
            | "claude-fable-5"
            | "claude-opus-5"
            | "claude-sonnet-5"
            | "claude-opus-4-8"
            | "claude-opus-4-7"
    );

    let mut body = json!({
        "model": model,
        "max_tokens": 16000,
        "stream": true,
        "system": sys,
        "messages": msgs,
    });
    if has_effort {
        body["output_config"] = json!({ "effort": effort });
    }
    if fb {
        body["fallbacks"] = json!("default");
    }

    let mut headers = vec![("x-api-key", key), ("anthropic-version", "2026-10-21")];
    if fb {
        headers.push(("anthropic-beta", "server-side-fallback-2026-07-01"));
    }

    let mut blocks: BTreeMap<usize, Map<String, Value>> = BTreeMap::new();
    let mut stop_reason = String::new();

    let res = sse_post(
        "https://api.anthropic.com/v1/messages",
        &headers,
        &body,
        cancelled,
        |resp| save_rate_limits("claude", resp, key_limits),
        |ev| {
            let t = ev.get("type").and_then(|v| v.as_str()).unwrap_or("");
            match t {
                "content_block_start" => {
                    if let (Some(idx), Some(cb)) = (
                        ev.get("index").and_then(|v| v.as_u64()),
                        ev.get("content_block").and_then(|v| v.as_object()),
                    ) {
                        blocks.insert(idx as usize, cb.clone());
                    }
                }
                "content_block_delta" => {
                    let Some(idx) = ev.get("index").and_then(|v| v.as_u64()) else {
                        return;
                    };
                    let Some(d) = ev.get("delta").and_then(|v| v.as_object()) else {
                        return;
                    };
                    let Some(b) = blocks.get_mut(&(idx as usize)) else {
                        return;
                    };
                    let dt = d.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    if dt == "text_delta" {
                        let txt = d.get("text").and_then(|v| v.as_str()).unwrap_or("");
                        let prev = b
                            .get("text")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        b.insert("text".to_string(), Value::String(prev + txt));
                        reply.push_str(txt);
                        sink.send(AppEvent::AiStreamDelta(txt.to_string()));
                    } else if dt == "thinking_delta" {
                        let th = d.get("thinking").and_then(|v| v.as_str()).unwrap_or("");
                        let prev = b
                            .get("thinking")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        b.insert("thinking".to_string(), Value::String(prev + th));
                        sink.send(AppEvent::AiThinking);
                    } else if dt == "signature_delta" {
                        let sig = d.get("signature").and_then(|v| v.as_str()).unwrap_or("");
                        b.insert("signature".to_string(), Value::String(sig.to_string()));
                    }
                }
                "message_delta" => {
                    if let Some(sr) = ev
                        .get("delta")
                        .and_then(|d| d.get("stop_reason"))
                        .and_then(|v| v.as_str())
                    {
                        stop_reason = sr.to_string();
                    }
                }
                "error" => {
                    let msg = ev
                        .get("error")
                        .and_then(|e| e.get("message"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("API error");
                    *err = Some(msg.to_string());
                }
                _ => {}
            }
        },
    );

    if let Err((code, msg)) = res {
        if !cancelled.load(Ordering::SeqCst) {
            *err = Some(msg);
            if code == 401 || code == 403 {
                *action = "key".to_string();
            }
        }
    }
    if stop_reason == "refusal" {
        *err = Some("The model declined this request.".to_string());
        return None;
    }
    if stop_reason == "max_tokens" {
        reply.push_str(" …");
        sink.send(AppEvent::AiStreamDelta(" …".to_string()));
    }
    Some(blocks.into_values().collect())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn chat_gpt_key(
    key: &str,
    model: &str,
    sys: &str,
    history: &[AiMessage],
    cancelled: &AtomicBool,
    sink: &EventSink,
    key_limits: &Arc<Mutex<HashMap<String, UsageInfo>>>,
    reply: &mut String,
    err: &mut Option<String>,
    action: &mut String,
) {
    let with_img = image_turn_indices(history);
    let mut msgs = vec![json!({ "role": "system", "content": sys })];
    for (idx, m) in history.iter().enumerate() {
        let content = if with_img.contains(&idx) && m.has_images() {
            let mut parts = Vec::new();
            if !m.content.trim().is_empty() {
                parts.push(json!({ "type": "text", "text": m.content }));
            }
            for f in m.live_images() {
                parts.push(json!({
                    "type": "image_url",
                    "image_url": { "url": format!("data:{};base64,{}", mime_of(&f), b64_file(&f)) }
                }));
            }
            Value::Array(parts)
        } else if m.images.is_some() {
            Value::String(text_or(&m.content, "[image]").to_string())
        } else {
            Value::String(m.content.clone())
        };
        msgs.push(json!({ "role": m.role, "content": content }));
    }

    let body = json!({ "model": model, "stream": true, "messages": msgs });
    let auth = format!("Bearer {}", key);
    let res = sse_post(
        "https://api.openai.com/v1/chat/completions",
        &[("Authorization", &auth)],
        &body,
        cancelled,
        |resp| save_rate_limits("gpt", resp, key_limits),
        |ev| {
            if let Some(choices) = ev.get("choices").and_then(|c| c.as_array()) {
                for ch in choices {
                    if let Some(txt) = ch
                        .get("delta")
                        .and_then(|d| d.get("content"))
                        .and_then(|t| t.as_str())
                    {
                        if !txt.is_empty() {
                            reply.push_str(txt);
                            sink.send(AppEvent::AiStreamDelta(txt.to_string()));
                        }
                    }
                }
            }
        },
    );
    if let Err((code, msg)) = res {
        if !cancelled.load(Ordering::SeqCst) {
            *err = Some(msg);
            if code == 401 || code == 403 {
                *action = "key".to_string();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn chat_gemini_key(
    key: &str,
    model: &str,
    sys: &str,
    history: &[AiMessage],
    cancelled: &AtomicBool,
    sink: &EventSink,
    reply: &mut String,
    err: &mut Option<String>,
    action: &mut String,
) {
    let with_img = image_turn_indices(history);
    let contents: Vec<Value> = history
        .iter()
        .enumerate()
        .map(|(idx, m)| {
            let include_img = with_img.contains(&idx);
            let mut parts = Vec::new();
            if include_img {
                for f in m.live_images() {
                    parts.push(json!({
                        "inline_data": { "mime_type": mime_of(&f), "data": b64_file(&f) }
                    }));
                }
            }
            let t = if m.images.is_some() {
                if include_img && m.has_images() {
                    m.content.as_str()
                } else {
                    text_or(&m.content, "[image]")
                }
            } else {
                m.content.as_str()
            };
            if !t.trim().is_empty() || parts.is_empty() {
                parts.push(json!({ "text": t }));
            }
            json!({
                "role": if m.role == "assistant" { "model" } else { "user" },
                "parts": parts,
            })
        })
        .collect();

    let body = json!({
        "systemInstruction": { "parts": [{ "text": sys }] },
        "contents": contents,
    });
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:streamGenerateContent?alt=sse",
        urlencoding::encode(model)
    );
    let res = sse_post(
        &url,
        &[("x-goog-api-key", key)],
        &body,
        cancelled,
        |_| {},
        |ev| {
            if let Some(cands) = ev.get("candidates").and_then(|c| c.as_array()) {
                for c in cands {
                    if let Some(parts) = c
                        .get("content")
                        .and_then(|ct| ct.get("parts"))
                        .and_then(|p| p.as_array())
                    {
                        for part in parts {
                            if part
                                .get("thought")
                                .and_then(|b| b.as_bool())
                                .unwrap_or(false)
                            {
                                sink.send(AppEvent::AiThinking);
                            } else if let Some(txt) = part.get("text").and_then(|t| t.as_str()) {
                                if !txt.is_empty() {
                                    reply.push_str(txt);
                                    sink.send(AppEvent::AiStreamDelta(txt.to_string()));
                                }
                            }
                        }
                    }
                }
            }
        },
    );
    if let Err((code, msg)) = res {
        if !cancelled.load(Ordering::SeqCst) {
            *err = Some(msg);
            if code == 401 || code == 403 {
                *action = "key".to_string();
            }
        }
    }
}

pub(super) fn save_rate_limits(
    p: &str,
    resp: &ureq::Response,
    store: &Arc<Mutex<HashMap<String, UsageInfo>>>,
) {
    let mut info = UsageInfo {
        at: epoch_now(),
        ..Default::default()
    };
    let specs: &[(&str, &str, &str)] = if p == "claude" {
        &[
            (
                "Request",
                "anthropic-ratelimit-requests-limit",
                "anthropic-ratelimit-requests-remaining",
            ),
            (
                "Token input",
                "anthropic-ratelimit-input-tokens-limit",
                "anthropic-ratelimit-input-tokens-remaining",
            ),
            (
                "Token output",
                "anthropic-ratelimit-output-tokens-limit",
                "anthropic-ratelimit-output-tokens-remaining",
            ),
        ]
    } else {
        &[
            (
                "Request",
                "x-ratelimit-limit-requests",
                "x-ratelimit-remaining-requests",
            ),
            (
                "Token",
                "x-ratelimit-limit-tokens",
                "x-ratelimit-remaining-tokens",
            ),
        ]
    };
    for &(label, lim_h, rem_h) in specs {
        let Some(lim) = resp.header(lim_h).and_then(|s| s.parse::<i64>().ok()) else {
            continue;
        };
        let Some(rem) = resp.header(rem_h).and_then(|s| s.parse::<i64>().ok()) else {
            continue;
        };
        if lim <= 0 {
            continue;
        }
        info.windows.push(UsageWindow {
            label: format!("{} / min", label),
            percent: 100.0 * (1.0 - (rem as f64 / lim as f64)),
            detail: format!("{} of {} left", rem, lim),
            resets_at: 0.0,
        });
    }
    if !info.windows.is_empty() {
        store.lock().unwrap().insert(p.to_string(), info);
    }
}

