//! AI Chat Backend: Claude · Gemini · GPT via official CLIs (claude · agy · codex)
//! and HTTP SSE streaming APIs, models discovery, usage/rate limits, & photo attachments.
//!
//! | file        | what's in it                                                          |
//! |-------------|-----------------------------------------------------------------------|
//! | mod.rs      | messages, conversations, status types; provider names, colors, models |
//! | service.rs  | `AiService`: chat state, sending a turn, sign-in, refreshing          |
//! | images.rs   | where chat files live; saving / shrinking attached pictures           |
//! | api.rs      | streaming over the providers' HTTP APIs (SSE), rate limits            |
//! | cli.rs      | finding and running the command-line tools                            |
//! | cli_chat.rs | streaming chats through the command-line tools                        |
//! | usage.rs    | model lists, usage and plan limits                                    |

mod images;
mod service;
mod cli;
mod api;
mod cli_chat;
mod usage;

pub(crate) use images::*;
pub(crate) use service::*;
pub(crate) use cli::*;
use api::*;
use cli_chat::*;
pub(crate) use usage::*;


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

