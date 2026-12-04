// AI Chat Backend: Claude · Gemini · GPT via official CLIs (claude · agy · codex)
// and HTTP SSE streaming APIs, models discovery, usage/rate limits, & photo attachments.

use crate::app_info::{data_dir, http_agent_builder, log_write, USER_AGENT};
use crate::services::{AppEvent, EventSink};
use crate::store::{read_json, strip_bom, unprotect, write_atomic, AppSettings};
use crate::theme::Color;
use base64::Engine;
use chrono::Local;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{ColorType, DynamicImage, GenericImageView, ImageEncoder};
use rand::Rng;
use regex::Regex;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_IMAGE_EDGE: u32 = 1600;
const IMAGE_ONLY_PROMPT: &str = "What's in this image?";

fn null_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AiMessage {
    #[serde(rename = "Role", deserialize_with = "null_default")]
    pub role: String,
    #[serde(rename = "Content", deserialize_with = "null_default")]
    pub content: String,
    #[serde(rename = "Provider", deserialize_with = "null_default")]
    pub provider: String,
    #[serde(rename = "Model", deserialize_with = "null_default")]
    pub model: String,
    #[serde(rename = "Method", deserialize_with = "null_default")]
    pub method: String,
    #[serde(rename = "Blocks", skip_serializing_if = "Option::is_none")]
    pub blocks: Option<Vec<Map<String, Value>>>,
    #[serde(rename = "Images", skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<String>>,
}

impl Default for AiMessage {
    fn default() -> Self {
        Self {
            role: "user".to_string(),
            content: String::new(),
            provider: String::new(),
            model: String::new(),
            method: String::new(),
            blocks: None,
            images: None,
        }
    }
}

impl AiMessage {
    pub fn live_images(&self) -> Vec<String> {
        self.images
            .as_ref()
            .map(|v| v.iter().filter(|p| Path::new(p).is_file()).cloned().collect())
            .unwrap_or_default()
    }

    pub fn has_images(&self) -> bool {
        !self.live_images().is_empty()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AiConversation {
    #[serde(rename = "Messages", deserialize_with = "null_default")]
    pub messages: Vec<AiMessage>,
    #[serde(rename = "Sessions", deserialize_with = "null_default")]
    pub sessions: HashMap<String, String>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AiStatus {
    pub cli: bool,
    pub signed_in: bool,
    pub key: bool,
}

#[derive(Clone, Debug, Default)]
pub struct UsageWindow {
    pub label: String,
    pub detail: String,
    pub percent: f64,
    pub resets_at: f64,
}

#[derive(Clone, Debug, Default)]
pub struct UsageInfo {
    pub plan: String,
    pub note: String,
    pub url: String,
    pub windows: Vec<UsageWindow>,
    pub at: f64,
}

pub const AI_PROVIDERS: &[&str] = &["claude", "gemini", "gpt"];

pub fn provider_label(p: &str) -> &'static str {
    match p {
        "claude" => "Claude",
        "gemini" => "Gemini",
        _ => "GPT",
    }
}

pub fn cli_name(p: &str) -> &'static str {
    match p {
        "claude" => "claude",
        "gemini" => "agy",
        _ => "codex",
    }
}

pub fn key_hint(p: &str) -> &'static str {
    match p {
        "claude" => "console.anthropic.com",
        "gemini" => "aistudio.google.com",
        _ => "platform.openai.com",
    }
}

pub fn brand_color(p: &str) -> Color {
    match p {
        "claude" => Color::hex("#d97757"),
        "gemini" => Color::hex("#7b9cff"),
        _ => Color::hex("#10a37f"),
    }
}

pub fn static_models(p: &str) -> Vec<(String, String)> {
    match p {
        "claude" => vec![
            ("claude-opus-5-5".into(), "Opus 5.5".into()),
            ("claude-sonnet-5-5".into(), "Sonnet 5.5".into()),
            ("claude-haiku-5-5".into(), "Haiku 5.5".into()),
            ("claude-fable-5-1".into(), "Fable 5.1".into()),
        ],
        "gemini" => vec![
            ("gemini-3.8-flash".into(), "Gemini 3.8 Flash".into()),
            ("gemini-3.1-pro-preview".into(), "Gemini 3.1 Pro".into()),
            ("gemini-2.5-pro".into(), "Gemini 2.5 Pro".into()),
            ("gemini-2.5-flash".into(), "Gemini 2.5 Flash".into()),
        ],
        _ => vec![
            ("gpt-5.6-terra".into(), "GPT-5.6 Terra".into()),
            ("gpt-5.6-luna".into(), "GPT-5.6 Luna".into()),
        ],
    }
}

pub fn friendly_model_name(provider: &str, model: &str) -> String {
    if model.is_empty() {
        return format!("{} · default model", provider_label(provider));
    }
    for (id, disp) in static_models(provider) {
        if id == model {
            return disp;
        }
    }
    model.to_string()
}

pub fn ai_img_dir() -> PathBuf {
    data_dir().join("ai-images")
}

fn ai_work_dir() -> PathBuf {
    data_dir().join("ai-work")
}

fn ai_chat_path() -> PathBuf {
    data_dir().join("ai-chat.json")
}

fn user_home() -> PathBuf {
    env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn agy_marker() -> PathBuf {
    user_home()
        .join(".gemini")
        .join("antigravity-cli")
        .join(".island-signed-in")
}

pub fn is_image_file(p: &str) -> bool {
    const EXTS: &[&str] = &[
        "png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff", "heic",
    ];
    Path::new(p)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
        .unwrap_or(false)
}

pub fn save_image_dynamic(img: &DynamicImage) -> Option<String> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let scaled = if w.max(h) > MAX_IMAGE_EDGE {
        let sc = MAX_IMAGE_EDGE as f64 / (w.max(h) as f64);
        let nw = ((w as f64 * sc).round() as u32).max(1);
        let nh = ((h as f64 * sc).round() as u32).max(1);
        img.resize_exact(nw, nh, FilterType::Lanczos3)
    } else {
        img.clone()
    };

    let dir = ai_img_dir();
    let _ = fs::create_dir_all(&dir);
    let rand_hex: u32 = rand::thread_rng().gen_range(0..0xFF_FFFF);
    let id = format!("{}-{:06x}", Local::now().format("%Y%m%d-%H%M%S"), rand_hex);

    let rgba = scaled.to_rgba8();
    let mut png_bytes = Vec::new();
    PngEncoder::new(&mut png_bytes)
        .write_image(
            rgba.as_raw(),
            rgba.width(),
            rgba.height(),
            ColorType::Rgba8.into(),
        )
        .ok()?;

    if png_bytes.len() > 1_500_000 {
        let rgb = scaled.to_rgb8();
        let mut jpg_bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut jpg_bytes, 88)
            .write_image(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                ColorType::Rgb8.into(),
            )
            .ok()?;
        let path = dir.join(format!("{}.jpg", id));
        fs::write(&path, jpg_bytes).ok()?;
        Some(path.to_string_lossy().into_owned())
    } else {
        let path = dir.join(format!("{}.png", id));
        fs::write(&path, png_bytes).ok()?;
        Some(path.to_string_lossy().into_owned())
    }
}

pub fn save_image_file(file: &str) -> Option<String> {
    let img = image::open(file).ok()?;
    save_image_dynamic(&img)
}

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
            "$host.UI.RawUI.WindowTitle = 'Dynamic Island · AI'; $env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User') + ';' + $env:Path; {}; Write-Host ''; if ($?) {{ Write-Host 'Done. You can close this window.' -ForegroundColor Green }} else {{ Write-Host 'That did not work - see the messages above.' -ForegroundColor Red }}; Read-Host 'Press Enter to close'",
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

// ============================================================================
// CLI Discovery & Execution
// ============================================================================

fn extra_cli_dirs() -> Vec<PathBuf> {
    let home = user_home();
    let mut v = vec![
        PathBuf::from(r"C:\Program Files\nodejs"),
        home.join(".local").join("bin"),
        home.join(".bun").join("bin"),
        home.join(".antigravity").join("bin"),
    ];
    if let Some(app) = env::var_os("APPDATA") {
        v.push(PathBuf::from(app).join("npm"));
    }
    if let Some(loc) = env::var_os("LOCALAPPDATA") {
        let lp = PathBuf::from(loc);
        v.push(lp.join("Programs").join("Antigravity").join("bin"));
        v.push(lp.join("agy").join("bin"));
    }
    v
}

pub fn which_cli(provider: &str) -> Option<String> {
    let name = cli_name(provider);
    let path_var = env::var("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = path_var
        .split(';')
        .filter(|s| !s.trim().is_empty())
        .map(|s| PathBuf::from(s.trim().trim_matches('"')))
        .collect();
    dirs.extend(extra_cli_dirs());

    for d in &dirs {
        for ext in [".exe", ".cmd", ".bat"] {
            let f = d.join(format!("{}{}", name, ext));
            if f.is_file() {
                return Some(f.to_string_lossy().into_owned());
            }
        }
    }

    if provider == "claude" {
        let home = user_home();
        for root in [".vscode", ".vscode-insiders", ".cursor", ".windsurf"] {
            let ext_dir = home.join(root).join("extensions");
            if let Ok(rd) = fs::read_dir(&ext_dir) {
                let mut candidates: Vec<PathBuf> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .map(|n| n.starts_with("anthropic.claude-code-"))
                            .unwrap_or(false)
                    })
                    .map(|p| p.join("resources").join("native-binary").join("claude.exe"))
                    .filter(|p| p.is_file())
                    .collect();
                candidates.sort();
                if let Some(best) = candidates.pop() {
                    return Some(best.to_string_lossy().into_owned());
                }
            }
        }
    }
    None
}

fn which_plain(name: &str) -> Option<String> {
    let path_var = env::var("PATH").unwrap_or_default();
    for d in path_var
        .split(';')
        .map(|s| PathBuf::from(s.trim().trim_matches('"')))
        .chain(extra_cli_dirs())
    {
        for ext in [".exe", ".cmd"] {
            let f = d.join(format!("{}{}", name, ext));
            if f.is_file() {
                return Some(f.to_string_lossy().into_owned());
            }
        }
    }
    None
}

fn resolve_cli_command(exe: &str, args: &[String]) -> Result<(String, Vec<String>), String> {
    let low = exe.to_ascii_lowercase();
    if low.ends_with(".cmd") || low.ends_with(".bat") {
        let raw = fs::read_to_string(exe).map_err(|e| e.to_string())?;
        let re = Regex::new(r#"(?i)%~?dp0%?\\([^"%\r\n]+?\.(?:js|cjs|mjs))"#).unwrap();
        let cap = re
            .captures(&raw)
            .ok_or_else(|| format!("Can't run {} safely.", exe))?;
        let dir = Path::new(exe).parent().unwrap_or_else(|| Path::new("."));
        let script = dir.join(&cap[1]).to_string_lossy().into_owned();
        let local_node = dir.join("node.exe");
        let node = if local_node.is_file() {
            local_node.to_string_lossy().into_owned()
        } else {
            which_plain("node").ok_or_else(|| "Node.js not found.".to_string())?
        };
        let mut out_args = Vec::with_capacity(args.len() + 1);
        out_args.push(script);
        out_args.extend(args.iter().cloned());
        Ok((node, out_args))
    } else {
        Ok((exe.to_string(), args.to_vec()))
    }
}

fn run_quick(exe: &str, args: &[&str], _timeout_ms: u64) -> String {
    let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let Ok((bin, full_args)) = resolve_cli_command(exe, &owned) else {
        return String::new();
    };
    let work = ai_work_dir();
    let _ = fs::create_dir_all(&work);
    Command::new(bin)
        .args(full_args)
        .current_dir(work)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn cli_signed_in(p: &str, exe: &str) -> bool {
    if p == "claude" {
        let out = run_quick(exe, &["auth", "status"], 12000);
        if let Ok(v) = serde_json::from_str::<Value>(strip_bom(&out)) {
            return v.get("loggedIn").and_then(|b| b.as_bool()).unwrap_or(false);
        }
        return false;
    }
    if p == "gpt" {
        let home = env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| user_home().join(".codex"));
        let auth = home.join("auth.json");
        if let Some(v) = read_json::<Value>(&auth) {
            let has_tok = v.get("tokens").map(|t| !t.is_null()).unwrap_or(false);
            let has_key = v
                .get("OPENAI_API_KEY")
                .map(|k| !k.is_null())
                .unwrap_or(false);
            return has_tok || has_key;
        }
        return false;
    }
    if p == "gemini" {
        return agy_marker().exists();
    }
    false
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

// ============================================================================
// HTTP SSE Streaming (Claude, GPT, Gemini)
// ============================================================================

fn image_turn_indices(history: &[AiMessage]) -> HashSet<usize> {
    history
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, m)| m.role == "user" && m.has_images())
        .take(4)
        .map(|(i, _)| i)
        .collect()
}

fn mime_of(path: &str) -> &'static str {
    if path.to_ascii_lowercase().ends_with(".jpg") || path.to_ascii_lowercase().ends_with(".jpeg") {
        "image/jpeg"
    } else {
        "image/png"
    }
}

fn b64_file(path: &str) -> String {
    fs::read(path)
        .map(|b| base64::engine::general_purpose::STANDARD.encode(b))
        .unwrap_or_default()
}

fn text_or<'a>(s: &'a str, fallback: &'a str) -> &'a str {
    if s.trim().is_empty() {
        fallback
    } else {
        s
    }
}

fn sse_post<F, H>(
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
fn chat_claude_key(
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
fn chat_gpt_key(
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
fn chat_gemini_key(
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

fn save_rate_limits(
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

// ============================================================================
// CLI Streaming (claude / codex / agy)
// ============================================================================

fn transcript_prompt(msgs: &[AiMessage], session: &str) -> String {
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
fn chat_cli(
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

fn classify_cli_err(text: &str, err: &mut Option<String>, action: &mut String) {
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

// ============================================================================
// Models & Usage Helpers
// ============================================================================

fn codex_models() -> Option<Vec<(String, String)>> {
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

fn agy_models() -> Vec<(String, String)> {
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

fn http_get_json(url: &str, headers: &[(&str, &str)]) -> Option<Value> {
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

fn fetch_api_models(p: &str, key: &str) -> Option<Vec<(String, String)>> {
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

fn epoch_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn parse_epoch(v: Option<&Value>) -> f64 {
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

fn load_claude_plan_usage(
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

fn load_codex_usage(out: &mut UsageInfo) {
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

fn collect_rollout_files(dir: &Path, out: &mut Vec<PathBuf>) {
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
