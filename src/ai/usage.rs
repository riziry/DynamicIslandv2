//! Model lists and usage / plan limits.

use super::*;

// ============================================================================
// Models & Usage Helpers
// ============================================================================

pub(super) fn codex_models() -> Option<Vec<(String, String)>> {
    let home = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| user_home().join(".codex"));
    let v = read_json::<Value>(&home.join("models_cache.json"))?;
    let arr = v.get("models")?.as_array()?;
    let mut out = Vec::new();
    for m in arr {
        if m.get("visibility").and_then(|s| s.as_str()) != Some("list") {
            continue;
        }
        let Some(slug) = m.get("slug").and_then(|s| s.as_str()) else {
            continue;
        };
        let disp = m
            .get("display_name")
            .and_then(|s| s.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(slug);
        out.push((slug.to_string(), disp.to_string()));
    }
    Some(out)
}

pub(super) fn agy_models() -> Vec<(String, String)> {
    let mut res = Vec::new();
    let Some(exe) = which_cli("gemini") else {
        return res;
    };
    let out = run_quick(&exe, &["models"], 15000);
    for line in out.lines() {
        let w = line
            .trim()
            .trim_start_matches(['*', '-', '•', ' '])
            .split_whitespace()
            .next()
            .unwrap_or("");
        if !w.is_empty()
            && w.chars().next().map(|c| c.is_alphanumeric()).unwrap_or(false)
            && w.contains('-')
            && !res.iter().any(|(id, _)| id == w)
        {
            res.push((w.to_string(), w.to_string()));
        }
    }
    res
}

pub(super) fn http_get_json(url: &str, headers: &[(&str, &str)]) -> Option<Value> {
    let agent = http_agent_builder()
        .timeout(Duration::from_secs(20))
        .user_agent(USER_AGENT)
        .build();
    let mut req = agent.get(url);
    for &(k, v) in headers {
        req = req.set(k, v);
    }
    let s = req.call().ok()?.into_string().ok()?;
    serde_json::from_str(strip_bom(&s)).ok()
}

pub(super) fn fetch_api_models(p: &str, key: &str) -> Option<Vec<(String, String)>> {
    if p == "claude" {
        let v = http_get_json(
            "https://api.anthropic.com/v1/models?limit=100",
            &[("x-api-key", key), ("anthropic-version", "2026-10-21")],
        )?;
        let arr = v.get("data")?.as_array()?;
        return Some(
            arr.iter()
                .filter_map(|m| {
                    let id = m.get("id")?.as_str()?;
                    let dn = m
                        .get("display_name")
                        .and_then(|s| s.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or(id);
                    Some((id.to_string(), dn.to_string()))
                })
                .collect(),
        );
    }
    if p == "gpt" {
        let auth = format!("Bearer {}", key);
        let v = http_get_json(
            "https://api.openai.com/v1/models",
            &[("Authorization", &auth)],
        )?;
        let bad = [
            "audio",
            "realtime",
            "transcribe",
            "tts",
            "image",
            "search",
            "embedding",
        ];
        let mut ids: Vec<String> = v
            .get("data")?
            .as_array()?
            .iter()
            .filter_map(|m| m.get("id")?.as_str())
            .filter(|id| {
                (id.starts_with("gpt-")
                    || id.starts_with("o1")
                    || id.starts_with("o3")
                    || id.starts_with("o4")
                    || id.starts_with("chatgpt"))
                    && !bad.iter().any(|b| id.contains(b))
            })
            .map(String::from)
            .collect();
        ids.sort_by(|a, b| b.cmp(a));
        return Some(ids.into_iter().map(|id| (id.clone(), id)).collect());
    }
    let v = http_get_json(
        "https://generativelanguage.googleapis.com/v1beta/models?pageSize=200",
        &[("x-goog-api-key", key)],
    )?;
    let arr = v.get("models")?.as_array()?;
    let mut out = Vec::new();
    for m in arr {
        let name = m.get("name").and_then(|s| s.as_str()).unwrap_or("");
        let supports = m
            .get("supportedGenerationMethods")
            .and_then(|a| a.as_array())
            .map(|a| a.iter().any(|x| x.as_str() == Some("generateContent")))
            .unwrap_or(false);
        if !supports || !name.contains("gemini") {
            continue;
        }
        let id = name.split('/').next_back().unwrap_or(name);
        let dn = m
            .get("displayName")
            .and_then(|s| s.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(id);
        out.push((id.to_string(), dn.to_string()));
    }
    Some(out)
}

pub(super) fn epoch_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub(super) fn parse_epoch(v: Option<&Value>) -> f64 {
    let Some(v) = v else { return 0.0 };
    if let Some(n) = v.as_f64() {
        return if n > 1e11 { n / 1000.0 } else { n };
    }
    if let Some(s) = v.as_str() {
        if let Ok(n) = s.parse::<f64>() {
            return if n > 1e11 { n / 1000.0 } else { n };
        }
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
            return dt.timestamp() as f64;
        }
    }
    0.0
}

pub fn reset_text(epoch: f64) -> String {
    let rem = epoch - epoch_now();
    if rem <= 0.0 {
        return String::new();
    }
    let mins = (rem / 60.0).floor() as i64;
    let hours = mins / 60;
    let days = hours / 24;
    if hours >= 24 {
        format!("resets in {}d {}h", days, hours % 24)
    } else if hours >= 1 {
        format!("resets in {}h {}m", hours, mins % 60)
    } else {
        format!("resets in {}m", mins)
    }
}

pub(super) fn load_claude_plan_usage(
    out: &mut UsageInfo,
    cache: &Arc<Mutex<Option<(Instant, UsageInfo)>>>,
) {
    let creds = read_json::<Value>(&user_home().join(".claude").join(".credentials.json"));
    let oauth = creds.as_ref().and_then(|c| c.get("claudeAiOauth"));
    if let Some(plan) = oauth
        .and_then(|o| o.get("subscriptionType"))
        .and_then(|v| v.as_str())
    {
        if !plan.is_empty() {
            let mut ch = plan.chars();
            if let Some(f) = ch.next() {
                out.plan = f.to_uppercase().collect::<String>() + ch.as_str();
            }
        }
    }

    if let Some((at, saved)) = cache.lock().unwrap().as_ref() {
        if at.elapsed().as_secs() < 300 {
            out.windows = saved.windows.clone();
            out.at = saved.at;
            return;
        }
    }

    let token = oauth
        .and_then(|o| o.get("accessToken"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let exp = parse_epoch(oauth.and_then(|o| o.get("expiresAt")));
    if !token.is_empty() && exp > epoch_now() {
        let auth = format!("Bearer {}", token);
        if let Some(d) = http_get_json(
            "https://api.anthropic.com/api/oauth/usage",
            &[
                ("Authorization", &auth),
                ("anthropic-beta", "oauth-2025-04-20"),
            ],
        ) {
            let mut wins = Vec::new();
            for (k, lbl) in [
                ("five_hour", "5-hour"),
                ("seven_day", "Week"),
                ("seven_day_opus", "Week · Opus"),
                ("seven_day_sonnet", "Week · Sonnet"),
            ] {
                if let Some(w) = d.get(k) {
                    if let Some(util) = w.get("utilization").and_then(|u| u.as_f64()) {
                        wins.push(UsageWindow {
                            label: lbl.to_string(),
                            detail: String::new(),
                            percent: util,
                            resets_at: parse_epoch(w.get("resets_at")),
                        });
                    }
                }
            }
            out.windows = wins.clone();
            out.at = epoch_now();
            *cache.lock().unwrap() = Some((
                Instant::now(),
                UsageInfo {
                    windows: wins,
                    at: out.at,
                    ..Default::default()
                },
            ));
            return;
        }
    }

    if let Some((_, saved)) = cache.lock().unwrap().as_ref() {
        out.windows = saved.windows.clone();
        out.at = saved.at;
        out.note = "Couldn't refresh; showing the last check.".to_string();
    } else {
        out.note =
            "Not available right now. Try again in a few minutes, or open the usage page."
                .to_string();
    }
}

pub(super) fn load_codex_usage(out: &mut UsageInfo) {
    let home = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| user_home().join(".codex"));
    let sessions_dir = home.join("sessions");
    if !sessions_dir.is_dir() {
        out.note = "Send a message to see your limits.".to_string();
        return;
    }
    let mut files = Vec::new();
    collect_rollout_files(&sessions_dir, &mut files);
    files.sort_by_key(|p| {
        fs::metadata(p)
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH)
    });
    files.reverse();

    for f in files.into_iter().take(10) {
        let Ok(raw) = fs::read_to_string(&f) else {
            continue;
        };
        let Some(last_line) = raw.lines().rev().find(|l| l.contains("\"rate_limits\"")) else {
            continue;
        };
        let Ok(ev) = serde_json::from_str::<Value>(last_line) else {
            continue;
        };
        let Some(rl) = ev.get("payload").and_then(|p| p.get("rate_limits")) else {
            continue;
        };
        if let Some(pt) = rl.get("plan_type").and_then(|v| v.as_str()) {
            if !pt.is_empty() {
                let mut ch = pt.chars();
                if let Some(first) = ch.next() {
                    out.plan = first.to_uppercase().collect::<String>() + ch.as_str();
                }
            }
        }
        for k in ["primary", "secondary"] {
            let Some(w) = rl.get(k) else { continue };
            if w.is_null() {
                continue;
            }
            let mins = w
                .get("window_minutes")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let label = match mins {
                300 => "5-hour".to_string(),
                1440 => "Day".to_string(),
                10080 => "Week".to_string(),
                43200 => "Month".to_string(),
                m if m < 1440 => format!("{:.0}-hour", m as f64 / 60.0),
                m => format!("{:.0}-day", m as f64 / 1440.0),
            };
            let pct = w
                .get("used_percent")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            out.windows.push(UsageWindow {
                label,
                detail: String::new(),
                percent: pct,
                resets_at: parse_epoch(w.get("resets_at")),
            });
        }
        if rl
            .get("rate_limit_reached_type")
            .and_then(|v| v.as_str())
            .map(|s| !s.is_empty())
            .unwrap_or(false)
        {
            out.note = "Limit reached.".to_string();
        }
        out.at = parse_epoch(ev.get("timestamp"));
        return;
    }
    out.note = "Send a message to see your limits.".to_string();
}

pub(super) fn collect_rollout_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_rollout_files(&p, out);
        } else if p
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.starts_with("rollout-") && n.ends_with(".jsonl"))
            .unwrap_or(false)
        {
            out.push(p);
        }
    }
}
