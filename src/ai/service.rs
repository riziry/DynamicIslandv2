//! `AiService`: the chat state, sending a turn, sign-in, refreshing models and usage.

use super::*;

pub struct AiService {
    pub chat: AiConversation,
    pub statuses: HashMap<String, AiStatus>,
    pub busy: bool,
    cancelled: Arc<AtomicBool>,
    active_child: Arc<Mutex<Option<u32>>>,
    key_limits: Arc<Mutex<HashMap<String, UsageInfo>>>,
    claude_plan_cache: Arc<Mutex<Option<(Instant, UsageInfo)>>>,
    sink: EventSink,
}

impl AiService {
    pub fn new(sink: EventSink, s: &AppSettings) -> Self {
        let chat = read_json::<AiConversation>(&ai_chat_path()).unwrap_or_default();
        let mut statuses = HashMap::new();
        for &p in AI_PROVIDERS {
            statuses.insert(
                p.to_string(),
                AiStatus {
                    cli: false,
                    signed_in: false,
                    key: !key_for(p, s).is_empty(),
                },
            );
        }
        let svc = Self {
            chat,
            statuses,
            busy: false,
            cancelled: Arc::new(AtomicBool::new(false)),
            active_child: Arc::new(Mutex::new(None)),
            key_limits: Arc::new(Mutex::new(HashMap::new())),
            claude_plan_cache: Arc::new(Mutex::new(None)),
            sink,
        };
        svc.clean_images(&[]);
        svc.refresh_status(s);
        svc
    }

    pub fn save_chat(&mut self) {
        while self.chat.messages.len() > 200 {
            self.chat.messages.remove(0);
        }
        if let Ok(json) = serde_json::to_string(&self.chat) {
            write_atomic(&ai_chat_path(), json.as_bytes());
        }
    }

    pub fn new_chat(&mut self) {
        self.cancel();
        self.chat = AiConversation::default();
        self.save_chat();
        self.clean_images(&[]);
    }

    pub fn clean_images(&self, keep: &[String]) {
        let dir = ai_img_dir();
        let Ok(rd) = fs::read_dir(&dir) else { return };
        let mut used: HashSet<String> = self
            .chat
            .messages
            .iter()
            .filter_map(|m| m.images.as_ref())
            .flatten()
            .map(|s| s.to_ascii_lowercase())
            .collect();
        for k in keep {
            used.insert(k.to_ascii_lowercase());
        }
        for entry in rd.flatten() {
            let p = entry.path();
            let low = p.to_string_lossy().to_ascii_lowercase();
            if !used.contains(&low) {
                let _ = fs::remove_file(p);
            }
        }
    }

    pub fn get_status(&self, p: &str, s: &AppSettings) -> AiStatus {
        let mut st = self.statuses.get(p).copied().unwrap_or_default();
        st.key = !key_for(p, s).is_empty();
        st
    }

    pub fn method_for(&self, p: &str, s: &AppSettings) -> String {
        if s.ai_method == "cli" || s.ai_method == "key" {
            return s.ai_method.clone();
        }
        let st = self.get_status(p, s);
        if st.signed_in {
            "cli".to_string()
        } else if st.key {
            "key".to_string()
        } else {
            "cli".to_string()
        }
    }

    pub fn model_for(&self, p: &str, s: &AppSettings) -> String {
        if let Some(m) = s.ai_models.get(p) {
            return m.clone();
        }
        if self.method_for(p, s) == "cli" && (p == "gemini" || p == "gpt") {
            return String::new();
        }
        static_models(p)
            .into_iter()
            .next()
            .map(|x| x.0)
            .unwrap_or_default()
    }

    pub fn refresh_status(&self, s: &AppSettings) {
        let sink = self.sink.clone();
        let keys: HashMap<String, bool> = AI_PROVIDERS
            .iter()
            .map(|&p| (p.to_string(), !key_for(p, s).is_empty()))
            .collect();
        thread::spawn(move || {
            let mut map = HashMap::new();
            for &p in AI_PROVIDERS {
                let exe = which_cli(p);
                let cli = exe.is_some();
                let signed_in = exe
                    .as_deref()
                    .map(|e| cli_signed_in(p, e))
                    .unwrap_or(false);
                let key = keys.get(p).copied().unwrap_or(false);
                map.insert(p.to_string(), AiStatus { cli, signed_in, key });
            }
            sink.send(AppEvent::AiStatusUpdated(map));
        });
    }

    pub fn sign_in(&self, p: &str, s: &AppSettings) {
        let exe = which_cli(p);
        let script = if p == "claude" {
            if let Some(e) = exe {
                format!(
                    "Write-Host 'Sign in to Claude - your browser opens; approve it there. A Pro/Max plan works.' -ForegroundColor Cyan; & {} auth login",
                    ps_quote(&e)
                )
            } else {
                "Write-Host 'Installing Claude Code first...' -ForegroundColor Cyan; irm https://claude.ai/install.ps1 | iex; & (Join-Path $env:USERPROFILE '.local\\bin\\claude.exe') auth login".to_string()
            }
        } else if p == "gpt" {
            let npm = which_plain("npm");
            if let Some(e) = exe {
                format!(
                    "Write-Host 'Sign in to ChatGPT (Codex CLI) - your browser opens.' -ForegroundColor Cyan; & {} login",
                    ps_quote(&e)
                )
            } else if let Some(n) = npm {
                format!(
                    "Write-Host 'Installing the Codex CLI first...' -ForegroundColor Cyan; & {} install -g @openai/codex@latest; $codex = Join-Path $env:APPDATA 'npm\\codex.cmd'; if (-not (Test-Path $codex)) {{ $codex = 'codex' }}; Write-Host 'Sign in to ChatGPT - your browser opens.' -ForegroundColor Cyan; & $codex login",
                    ps_quote(&n)
                )
            } else {
                "Write-Host 'The Codex CLI needs Node.js. Installing Node.js LTS with winget...' -ForegroundColor Yellow; winget install -e --id OpenJS.NodeJS.LTS --accept-source-agreements --accept-package-agreements; $env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User'); Write-Host 'Installing the Codex CLI...' -ForegroundColor Cyan; npm install -g @openai/codex@latest; $codex = Join-Path $env:APPDATA 'npm\\codex.cmd'; if (-not (Test-Path $codex)) { $codex = 'codex' }; Write-Host 'Sign in to ChatGPT - your browser opens.' -ForegroundColor Cyan; & $codex login".to_string()
            }
        } else {
            let marker = agy_marker().to_string_lossy().into_owned();
            let login = format!(
                "Write-Host 'Sign in to Gemini (Antigravity CLI).' -ForegroundColor Cyan; Write-Host 'Open the link below, sign in with Google, copy the authorization code, paste it here and press Enter (within 60 s).'; Remove-Item -Force -ErrorAction SilentlyContinue {}; Push-Location $env:TEMP; & $agy -p 'Reply with just: signed in'; $ok = $LASTEXITCODE -eq 0; Pop-Location; if ($ok) {{ New-Item -Force -ItemType File {} | Out-Null }}",
                ps_quote(&marker),
                ps_quote(&marker)
            );
            if let Some(e) = exe {
                format!("$agy = {}; {}", ps_quote(&e), login)
            } else {
                format!(
                    "Write-Host 'Installing the Antigravity CLI (agy) first - just the CLI, not the full app...' -ForegroundColor Cyan; try {{ irm https://antigravity.google/cli/install.ps1 | iex }} catch {{ Write-Host $_ -ForegroundColor Red }}; $ErrorActionPreference = 'Continue'; Set-StrictMode -Off; $agy = Join-Path $env:LOCALAPPDATA 'agy\\bin\\agy.exe'; if (Test-Path $agy) {{ Write-Host ''; {} }} else {{ Write-Host 'Install failed - check your connection and click Sign in again.' -ForegroundColor Red }}",
                    login
                )
            }
        };
        self.run_console(&script, s);
    }

    pub fn update_cli(&self, p: &str, s: &AppSettings) {
        let Some(exe) = which_cli(p) else {
            self.sign_in(p, s);
            return;
        };
        let cmd = if p == "gpt" {
            "npm install -g @openai/codex@latest".to_string()
        } else {
            format!("& {} update", ps_quote(&exe))
        };
        self.run_console(
            &format!(
                "Write-Host 'Updating {}...' -ForegroundColor Cyan; {}",
                cli_name(p),
                cmd
            ),
            s,
        );
    }

    fn run_console(&self, script: &str, s: &AppSettings) {
        let full = format!(
            "$host.UI.RawUI.WindowTitle = '{} · AI'; $env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User') + ';' + $env:Path; {}; Write-Host ''; if ($?) {{ Write-Host 'Done. You can close this window.' -ForegroundColor Green }} else {{ Write-Host 'That did not work - see the messages above.' -ForegroundColor Red }}; Read-Host 'Press Enter to close'",
            crate::app_info::APP_NAME,
            script
        );
        let sink = self.sink.clone();
        let s_clone = s.clone();
        thread::spawn(move || {
            if let Ok(mut child) = Command::new("powershell.exe")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &full])
                .spawn()
            {
                let _ = child.wait();
                let mut map = HashMap::new();
                for &p in AI_PROVIDERS {
                    let exe = which_cli(p);
                    let cli = exe.is_some();
                    let signed_in = exe
                        .as_deref()
                        .map(|e| cli_signed_in(p, e))
                        .unwrap_or(false);
                    map.insert(
                        p.to_string(),
                        AiStatus {
                            cli,
                            signed_in,
                            key: !key_for(p, &s_clone).is_empty(),
                        },
                    );
                }
                sink.send(AppEvent::AiStatusUpdated(map));
            }
        });
    }

    pub fn fetch_models(&self, p: &str, s: &AppSettings) {
        let prov = p.to_string();
        let method = self.method_for(p, s);
        let key = key_for(p, s);
        let sink = self.sink.clone();
        thread::spawn(move || {
            let mut list: Vec<(String, String)> = Vec::new();
            if method == "key" && !key.is_empty() {
                list = fetch_api_models(&prov, &key).unwrap_or_default();
            } else if method == "cli" && prov == "gpt" {
                list.push((String::new(), "Default".to_string()));
                if let Some(cm) = codex_models() {
                    list.extend(cm);
                }
                if list.len() == 1 {
                    list.extend(static_models(&prov));
                }
            } else if method == "cli" && prov == "gemini" {
                list.push((String::new(), "Default".to_string()));
                list.extend(agy_models());
            }
            if list.is_empty() {
                list = static_models(&prov);
            }
            sink.send(AppEvent::AiModelsLoaded {
                provider: prov,
                models: list,
            });
        });
    }

    pub fn fetch_usage(&self, p: &str, s: &AppSettings) {
        let prov = p.to_string();
        let method = self.method_for(p, s);
        let sink = self.sink.clone();
        let key_limits = self.key_limits.clone();
        let claude_cache = self.claude_plan_cache.clone();

        thread::spawn(move || {
            let mut info = UsageInfo {
                url: match prov.as_str() {
                    "claude" => {
                        if method == "cli" {
                            "https://claude.ai/settings/usage".to_string()
                        } else {
                            "https://console.anthropic.com/usage".to_string()
                        }
                    }
                    "gpt" => {
                        if method == "cli" {
                            "https://chatgpt.com/codex/settings/usage".to_string()
                        } else {
                            "https://platform.openai.com/usage".to_string()
                        }
                    }
                    _ => "https://aistudio.google.com/usage".to_string(),
                },
                ..Default::default()
            };

            if prov == "claude" && method == "cli" {
                load_claude_plan_usage(&mut info, &claude_cache);
            } else if prov == "gpt" && method == "cli" {
                load_codex_usage(&mut info);
            } else if method == "key" && prov != "gemini" {
                if let Some(saved) = key_limits.lock().unwrap().get(&prov) {
                    info.windows = saved.windows.clone();
                    info.at = saved.at;
                }
                info.note =
                    "API rate limits from your last reply. Spending is on the usage page."
                        .to_string();
            } else {
                info.note =
                    "Google doesn't report the remaining quota. See the usage page.".to_string();
            }

            sink.send(AppEvent::AiUsageLoaded {
                provider: prov,
                usage: info,
            });
        });
    }

    pub fn cancel(&mut self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(pid) = self.active_child.lock().unwrap().take() {
            let _ = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
    }

    pub fn send(&mut self, text: String, images: Vec<String>, s: &AppSettings) {
        if self.busy {
            return;
        }
        let p = s.ai_provider.clone();
        let method = self.method_for(&p, s);
        let model = self.model_for(&p, s);
        let key = key_for(&p, s);
        let effort = s.effort.clone();

        self.busy = true;
        self.cancelled.store(false, Ordering::SeqCst);

        let user_msg = AiMessage {
            role: "user".to_string(),
            content: text,
            provider: p.clone(),
            model: model.clone(),
            method: method.clone(),
            blocks: None,
            images: if images.is_empty() {
                None
            } else {
                Some(images)
            },
        };
        self.chat.messages.push(user_msg);
        let history = self.chat.messages.clone();

        let prev_asst = history[..history.len() - 1]
            .iter()
            .rev()
            .find(|m| m.role == "assistant");
        let session = if method == "cli"
            && prev_asst
                .map(|m| m.provider == p && m.method == "cli")
                .unwrap_or(false)
        {
            self.chat.sessions.get(&p).cloned().unwrap_or_default()
        } else {
            String::new()
        };

        let mut sys = s.system_prompt.trim().to_string();
        let uname = s.user_name.trim();
        if !uname.is_empty() {
            sys.push_str(&format!("\nThe user's name is {}.", uname));
        }

        let sink = self.sink.clone();
        let cancelled = self.cancelled.clone();
        let active_child = self.active_child.clone();
        let key_limits = self.key_limits.clone();

        thread::spawn(move || {
            let mut reply = String::new();
            let mut err: Option<String> = None;
            let mut action = String::new();
            let mut new_session: Option<String> = None;
            let mut blocks: Option<Vec<Map<String, Value>>> = None;

            if method == "key" {
                if key.is_empty() {
                    err = Some(format!("No API key saved for {}.", provider_label(&p)));
                    action = "key".to_string();
                } else if p == "claude" {
                    blocks = chat_claude_key(
                        &key,
                        &model,
                        &effort,
                        &sys,
                        &history,
                        &cancelled,
                        &sink,
                        &key_limits,
                        &mut reply,
                        &mut err,
                        &mut action,
                    );
                } else if p == "gpt" {
                    chat_gpt_key(
                        &key,
                        &model,
                        &sys,
                        &history,
                        &cancelled,
                        &sink,
                        &key_limits,
                        &mut reply,
                        &mut err,
                        &mut action,
                    );
                } else {
                    chat_gemini_key(
                        &key,
                        &model,
                        &sys,
                        &history,
                        &cancelled,
                        &sink,
                        &mut reply,
                        &mut err,
                        &mut action,
                    );
                }
            } else {
                chat_cli(
                    &p,
                    &model,
                    &sys,
                    &history,
                    &session,
                    &cancelled,
                    &active_child,
                    &sink,
                    &mut reply,
                    &mut new_session,
                    &mut err,
                    &mut action,
                );
            }

            if cancelled.load(Ordering::SeqCst) {
                err = None;
                action = "cancelled".to_string();
            }

            *active_child.lock().unwrap() = None;
            sink.send(AppEvent::AiDone {
                provider: p,
                model,
                method,
                reply,
                blocks,
                new_session,
                err,
                action,
            });
        });
    }

    pub fn complete_turn(
        &mut self,
        provider: String,
        model: String,
        method: String,
        reply: String,
        blocks: Option<Vec<Map<String, Value>>>,
        new_session: Option<String>,
        err: &Option<String>,
    ) {
        self.busy = false;
        if let Some(ns) = new_session {
            self.chat.sessions.insert(provider.clone(), ns);
        }
        if err.is_none() && !reply.is_empty() {
            self.chat.messages.push(AiMessage {
                role: "assistant".to_string(),
                content: reply,
                provider,
                model,
                method,
                blocks,
                images: None,
            });
        } else if reply.is_empty() {
            if self
                .chat
                .messages
                .last()
                .map(|m| m.role == "user")
                .unwrap_or(false)
            {
                self.chat.messages.pop();
            }
        }
        self.save_chat();
    }
}

pub fn key_for(p: &str, s: &AppSettings) -> String {
    let env_name = match p {
        "claude" => "ANTHROPIC_API_KEY",
        "gemini" => "GEMINI_API_KEY",
        _ => "OPENAI_API_KEY",
    };
    if let Ok(v) = env::var(env_name) {
        if !v.trim().is_empty() {
            return v.trim().to_string();
        }
    }
    s.ai_keys
        .get(p)
        .map(|enc| unprotect(enc))
        .unwrap_or_default()
}

