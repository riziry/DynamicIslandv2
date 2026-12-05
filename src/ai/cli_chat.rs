//! Streaming chats through the command-line tools.

use super::*;

// ============================================================================
// CLI Streaming (claude / codex / agy)
// ============================================================================

pub(super) fn transcript_prompt(msgs: &[AiMessage], session: &str) -> String {
    let last_msg = &msgs[msgs.len() - 1];
    let last = if last_msg.has_images() {
        text_or(&last_msg.content, IMAGE_ONLY_PROMPT)
    } else {
        last_msg.content.as_str()
    };
    if !session.is_empty() || msgs.len() == 1 {
        return last.to_string();
    }
    let mut sb = String::from("Conversation so far:");
    let start = msgs.len().saturating_sub(21);
    for m in &msgs[start..msgs.len() - 1] {
        let role = if m.role == "user" {
            "User"
        } else {
            "Assistant"
        };
        let img_tag = if m.images.is_some() {
            "[image attached] "
        } else {
            ""
        };
        sb.push_str(&format!("\n\n[{}]\n{}{}", role, img_tag, m.content));
    }
    sb.push_str(&format!(
        "\n---\nReply to the user's latest message:\n{}",
        last
    ));
    if sb.len() > 24000 {
        let idx = sb
            .char_indices()
            .rev()
            .take_while(|(i, _)| sb.len() - *i <= 24000)
            .last()
            .map(|(i, _)| i)
            .unwrap_or(0);
        sb[idx..].to_string()
    } else {
        sb
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn chat_cli(
    p: &str,
    model: &str,
    sys: &str,
    msgs: &[AiMessage],
    session: &str,
    cancelled: &AtomicBool,
    active_child: &Arc<Mutex<Option<u32>>>,
    sink: &EventSink,
    reply: &mut String,
    new_session: &mut Option<String>,
    err: &mut Option<String>,
    action: &mut String,
) {
    let Some(exe) = which_cli(p) else {
        *err = Some(format!("The {} CLI isn't installed.", cli_name(p)));
        *action = "login".to_string();
        return;
    };

    let mut prompt = transcript_prompt(msgs, session);
    // Claude Code takes the system prompt as a flag (below). The Codex and Gemini CLIs have no
    // such flag, so the instructions used to be dropped for them entirely: lead every turn with
    // them instead (every turn, not just the first, so an edited instruction applies to a
    // resumed conversation too).
    if p != "claude" && !sys.trim().is_empty() {
        prompt = format!(
            "<system_instructions>\n{}\n</system_instructions>\n\n{}",
            sys.trim(),
            prompt
        );
    }
    let images = msgs.last().map(|m| m.live_images()).unwrap_or_default();
    let mut args: Vec<String> = Vec::new();
    let mut stdin_prompt = false;

    if p == "claude" {
        args.extend(
            [
                "-p",
                "--output-format",
                "stream-json",
                "--verbose",
                "--include-partial-messages",
                "--tools",
                "",
                "--strict-mcp-config",
                "--setting-sources",
                "",
                "--system-prompt",
                sys,
            ]
            .into_iter()
            .map(String::from),
        );
        if !images.is_empty() {
            args.push("--input-format".into());
            args.push("stream-json".into());
            let mut content: Vec<Value> = images
                .iter()
                .map(|f| {
                    json!({
                        "type": "image",
                        "source": {
                            "type": "base64",
                            "media_type": mime_of(f),
                            "data": b64_file(f),
                        }
                    })
                })
                .collect();
            content.push(json!({ "type": "text", "text": prompt }));
            prompt = serde_json::to_string(&json!({
                "type": "user",
                "message": { "role": "user", "content": content }
            }))
            .unwrap_or_default()
                + "\n";
        }
        if !model.is_empty() {
            args.push("--model".into());
            args.push(model.into());
        }
        if !session.is_empty() {
            args.push("--resume".into());
            args.push(session.into());
        }
        stdin_prompt = true;
    } else if p == "gpt" {
        let mut common: Vec<String> = [
            "--json",
            "--skip-git-repo-check",
            "--ignore-user-config",
            "-c",
            "sandbox_mode=\"read-only\"",
            "-c",
            "approval_policy=\"never\"",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        if !model.is_empty() {
            common.push("-m".into());
            common.push(model.into());
        }
        args.push("exec".into());
        if !session.is_empty() {
            args.push("resume".into());
            args.extend(common);
            args.push(session.into());
        } else {
            args.extend(common);
        }
        for f in &images {
            args.push("--image".into());
            args.push(f.clone());
        }
        args.push("--".into());
        args.push(prompt.clone());
    } else {
        if !images.is_empty() {
            prompt.push_str(&format!(
                "\n\nAttached image{} (open with your file viewing tool before answering):\n{}",
                if images.len() > 1 { "s" } else { "" },
                images.join("\n")
            ));
            args.push("--add-dir".into());
            args.push(ai_img_dir().to_string_lossy().into_owned());
        }
        args.extend(["-p".into(), prompt.clone(), "--output-format".into(), "stream-json".into()]);
        if !model.is_empty() {
            args.push("--model".into());
            args.push(model.into());
        }
        if !session.is_empty() {
            args.push("--conversation".into());
            args.push(session.into());
        }
    }

    let (bin, full_args) = match resolve_cli_command(&exe, &args) {
        Ok(x) => x,
        Err(e) => {
            *err = Some(e);
            return;
        }
    };

    let work = ai_work_dir();
    let _ = fs::create_dir_all(&work);
    let mut child: Child = match Command::new(&bin)
        .args(&full_args)
        .current_dir(&work)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            log_write(&format!("cli spawn {}: {}", bin, e));
            *err = Some(e.to_string());
            return;
        }
    };

    *active_child.lock().unwrap() = Some(child.id());

    if let Some(mut sin) = child.stdin.take() {
        if stdin_prompt {
            let _ = sin.write_all(prompt.as_bytes());
        }
        drop(sin);
    }

    let stderr_pipe = child.stderr.take();
    let stderr_handle = thread::spawn(move || {
        let mut s = String::new();
        if let Some(se) = stderr_pipe {
            let rd = BufReader::new(se);
            for l in rd.lines().flatten() {
                s.push_str(&l);
                s.push('\n');
            }
        }
        s
    });

    let mut got_text = false;
    let mut cli_err: Option<String> = None;

    if let Some(so) = child.stdout.take() {
        let rd = BufReader::new(so);
        for line_res in rd.lines() {
            if cancelled.load(Ordering::SeqCst) {
                break;
            }
            let Ok(line) = line_res else { break };
            let trimmed = line.trim();
            if !trimmed.starts_with('{') {
                continue;
            }
            let Ok(ev) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };

            if p == "claude" {
                let t = ev.get("type").and_then(|v| v.as_str()).unwrap_or("");
                if t == "system"
                    && ev.get("subtype").and_then(|v| v.as_str()) == Some("init")
                {
                    if let Some(sid) = ev.get("session_id").and_then(|v| v.as_str()) {
                        if !sid.is_empty() {
                            *new_session = Some(sid.to_string());
                        }
                    }
                } else if t == "stream_event" {
                    if let Some(e) = ev.get("event") {
                        if e.get("type").and_then(|v| v.as_str()) == Some("content_block_delta") {
                            if let Some(d) = e.get("delta") {
                                let dt = d.get("type").and_then(|v| v.as_str()).unwrap_or("");
                                if dt == "text_delta" {
                                    if let Some(txt) = d.get("text").and_then(|v| v.as_str()) {
                                        got_text = true;
                                        reply.push_str(txt);
                                        sink.send(AppEvent::AiStreamDelta(txt.to_string()));
                                    }
                                } else if dt == "thinking_delta" {
                                    sink.send(AppEvent::AiThinking);
                                }
                            }
                        }
                    }
                } else if t == "result"
                    && ev.get("is_error").and_then(|v| v.as_bool()).unwrap_or(false)
                {
                    let r = ev
                        .get("result")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Claude returned an error");
                    cli_err = Some(r.to_string());
                }
            } else if p == "gpt" {
                let t = ev.get("type").and_then(|v| v.as_str()).unwrap_or("");
                if t == "thread.started" {
                    if let Some(tid) = ev.get("thread_id").and_then(|v| v.as_str()) {
                        if !tid.is_empty() {
                            *new_session = Some(tid.to_string());
                        }
                    }
                } else if matches!(t, "item.started" | "item.updated" | "item.completed") {
                    if let Some(item) = ev.get("item") {
                        let kind = item
                            .get("type")
                            .or_else(|| item.get("item_type"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        if kind == "reasoning" {
                            sink.send(AppEvent::AiThinking);
                        } else if matches!(kind, "agent_message" | "assistant_message")
                            && t == "item.completed"
                        {
                            if let Some(txt) = item.get("text").and_then(|v| v.as_str()) {
                                if !txt.is_empty() {
                                    let chunk = if got_text {
                                        format!("\n\n{}", txt)
                                    } else {
                                        txt.to_string()
                                    };
                                    got_text = true;
                                    reply.push_str(&chunk);
                                    sink.send(AppEvent::AiStreamDelta(chunk));
                                }
                            }
                        }
                    }
                } else if t == "error" || t == "turn.failed" {
                    let msg = ev
                        .get("message")
                        .and_then(|v| v.as_str())
                        .or_else(|| {
                            ev.get("error")
                                .and_then(|e| e.get("message"))
                                .and_then(|v| v.as_str())
                        })
                        .unwrap_or("Codex error");
                    cli_err = Some(msg.to_string());
                }
            } else {
                let t = ev.get("event").and_then(|v| v.as_str()).unwrap_or("");
                if t == "init" {
                    if let Some(cid) = ev.get("conversation_id").and_then(|v| v.as_str()) {
                        if !cid.is_empty() {
                            *new_session = Some(cid.to_string());
                        }
                    }
                } else if t == "step_update" {
                    if let Some(st) = ev.get("step_update") {
                        if st.get("step_type").and_then(|v| v.as_str()) == Some("agent_response") {
                            if let Some(td) = st.get("text_delta").and_then(|v| v.as_str()) {
                                if !td.is_empty() {
                                    got_text = true;
                                    reply.push_str(td);
                                    sink.send(AppEvent::AiStreamDelta(td.to_string()));
                                }
                            }
                        }
                    }
                } else if t == "result" {
                    if let Some(res) = ev.get("result") {
                        let stt = res.get("status").and_then(|v| v.as_str()).unwrap_or("");
                        if !stt.is_empty() && stt != "SUCCESS" {
                            let em = res
                                .get("error")
                                .and_then(|v| v.as_str())
                                .filter(|s| !s.is_empty())
                                .map(String::from)
                                .unwrap_or_else(|| format!("Antigravity: {}", stt.to_lowercase()));
                            cli_err = Some(em);
                        } else if !got_text {
                            if let Some(resp_s) = res.get("response").and_then(|v| v.as_str()) {
                                if !resp_s.is_empty() {
                                    got_text = true;
                                    reply.push_str(resp_s);
                                    sink.send(AppEvent::AiStreamDelta(resp_s.to_string()));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let status = child.wait().ok();
    let code = status.and_then(|s| s.code()).unwrap_or(0);
    let stderr = stderr_handle.join().unwrap_or_default();

    if cancelled.load(Ordering::SeqCst) {
        return;
    }

    let combined_low = format!(
        "{} {}",
        cli_err.as_deref().unwrap_or(""),
        stderr
    )
    .to_ascii_lowercase();

    if p == "gemini" && combined_low.contains("authenticat") {
        let _ = fs::remove_file(agy_marker());
        *err = Some("Not signed in to Antigravity.".to_string());
        *action = "login".to_string();
        return;
    }

    if let Some(ce) = cli_err {
        classify_cli_err(&ce, err, action);
        return;
    }

    if code != 0 && !got_text {
        let tail: Vec<&str> = stderr
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.contains("codex_models_manager"))
            .collect();
        let msg = if !tail.is_empty() {
            tail[tail.len().saturating_sub(6)..].join("\n")
        } else {
            format!("{} exited with status {}", cli_name(p), code)
        };
        classify_cli_err(&msg, err, action);
    }
}

pub(super) fn classify_cli_err(text: &str, err: &mut Option<String>, action: &mut String) {
    let low = text.to_ascii_lowercase();
    *action = if ["newer version", "or newer is required", "please upgrade", "claude update"]
        .iter()
        .any(|k| low.contains(k))
    {
        "update".to_string()
    } else if ["not logged in", "log in", "login", "unauthori", "authenticat"]
        .iter()
        .any(|k| low.contains(k))
    {
        "login".to_string()
    } else {
        String::new()
    };
    let trimmed = text.trim();
    *err = Some(if trimmed.chars().count() > 600 {
        trimmed.chars().take(600).collect()
    } else {
        trimmed.to_string()
    });
}

