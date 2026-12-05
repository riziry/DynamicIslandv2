// 100% backwards-compatible persistence for settings.json, todos.json, DPAPI keys, and HKCU Run.
use crate::app_info::{data_dir, log_write};
use base64::Engine;
use chrono::{Datelike, Local, Timelike};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};
use windows::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};

pub const DEFAULT_PROMPT: &str = "You are an assistant inside a Windows Dynamic Island. Answer concisely. Use Markdown only when it helps (code blocks, short lists). Reply in the user's language.";

fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    #[serde(rename = "UserName", deserialize_with = "null_default")]
    pub user_name: String,
    #[serde(rename = "Welcome")]
    pub welcome: bool,
    #[serde(rename = "WelcomeMode")]
    pub welcome_mode: i32,
    #[serde(rename = "GreetingText", deserialize_with = "null_default")]
    pub greeting_text: String,
    #[serde(rename = "LastWelcomeBoot", deserialize_with = "null_default")]
    pub last_welcome_boot: String,

    #[serde(rename = "AnimMode")]
    pub anim_mode: i32,
    #[serde(rename = "AnimCustom")]
    pub anim_custom: f64,
    #[serde(rename = "Springy")]
    pub springy: bool,
    #[serde(rename = "ContentMotion")]
    pub content_motion: bool,
    #[serde(rename = "ExtraMotion")]
    pub extra_motion: bool,
    #[serde(rename = "Shadows")]
    pub shadows: bool,
    #[serde(rename = "Renderer")]
    pub renderer: i32,

    #[serde(rename = "Font")]
    pub font: i32,
    #[serde(rename = "FontCustom", deserialize_with = "null_default")]
    pub font_custom: String,

    #[serde(rename = "Size")]
    pub size: i32,
    #[serde(rename = "Scale")]
    pub scale: f64,
    #[serde(rename = "ExpandedWidth")]
    pub expanded_width: i32,
    #[serde(rename = "OffsetX")]
    pub offset_x: i32,
    #[serde(rename = "OffsetY")]
    pub offset_y: i32,

    #[serde(rename = "Style")]
    pub style: i32,
    #[serde(rename = "Shape")]
    pub shape: i32,
    #[serde(rename = "Tint")]
    pub tint: i32,
    #[serde(rename = "Outline")]
    pub outline: i32,
    #[serde(rename = "OutlineWidth")]
    pub outline_width: f64,

    #[serde(rename = "Visibility")]
    pub visibility: i32,
    #[serde(rename = "ShowWhenIdle")]
    pub show_when_idle: bool,
    #[serde(rename = "FullscreenNotch")]
    pub fullscreen_notch: bool,
    #[serde(rename = "FullscreenQuiet")]
    pub fullscreen_quiet: bool,

    #[serde(rename = "IdleClock")]
    pub idle_clock: bool,
    #[serde(rename = "Clock24h")]
    pub clock_24h: bool,
    #[serde(rename = "ClockSeconds")]
    pub clock_seconds: bool,
    #[serde(rename = "IdleDate")]
    pub idle_date: bool,
    /// While music has the closed pill, keep the clock / date in a bubble beside it
    #[serde(rename = "ClockBubble")]
    pub clock_bubble: bool,

    #[serde(rename = "HoverExpand")]
    pub hover_expand: bool,
    #[serde(rename = "PauseOnHover")]
    pub pause_on_hover: bool,
    #[serde(rename = "ScrollVolume")]
    pub scroll_volume: bool,
    #[serde(rename = "InvertSwipe")]
    pub invert_swipe: bool,
    #[serde(rename = "LoopPages")]
    pub loop_pages: bool,

    #[serde(rename = "Waveform")]
    pub waveform: i32,
    #[serde(rename = "AmbientMedia")]
    pub ambient_media: bool,

    #[serde(rename = "OsdMs")]
    pub osd_ms: i32,
    #[serde(rename = "SystemMs")]
    pub system_ms: i32,
    #[serde(rename = "TrackMs")]
    pub track_ms: i32,

    #[serde(rename = "EvVolume")]
    pub ev_volume: bool,
    #[serde(rename = "EvBrightness")]
    pub ev_brightness: bool,
    #[serde(rename = "EvCharging")]
    pub ev_charging: bool,
    #[serde(rename = "EvLowBattery")]
    pub ev_low_battery: bool,
    #[serde(rename = "EvNetwork")]
    pub ev_network: bool,
    #[serde(rename = "EvBluetooth")]
    pub ev_bluetooth: bool,
    #[serde(rename = "EvDisplay")]
    pub ev_display: bool,
    #[serde(rename = "EvMic")]
    pub ev_mic: bool,
    #[serde(rename = "EvTrack")]
    pub ev_track: bool,
    /// A note when an app starts using the camera or the microphone.
    #[serde(rename = "EvPrivacy")]
    pub ev_privacy: bool,
    /// Green (camera) / orange (microphone) dot on the island while an app uses them.
    #[serde(rename = "PrivacyDots")]
    pub privacy_dots: bool,
    /// Synced lyrics on the Media page (LRCLIB). Off = nothing is sent anywhere.
    #[serde(rename = "Lyrics")]
    pub lyrics: bool,
    /// While music has the closed island, show the line being sung on it too (synced lyrics only).
    #[serde(rename = "LyricsOnPill")]
    pub lyrics_on_pill: bool,
    /// Per-song timing nudges for lyrics ("title|artist" → seconds; + = the words come later).
    #[serde(rename = "LyricsOffsets", deserialize_with = "null_default")]
    pub lyrics_offsets: HashMap<String, f64>,
    /// Timing for every song's lyrics (seconds; + = the words come later), e.g. for Bluetooth
    /// headphones that lag. Added to each song's own nudge.
    #[serde(rename = "LyricsDelay")]
    pub lyrics_delay: f64,
    /// Caffeine (keep the PC and screen awake), remembered across restarts and updates.
    #[serde(rename = "Caffeine")]
    pub caffeine: bool,
    #[serde(rename = "EvClipboard")]
    pub ev_clipboard: bool,

    #[serde(rename = "LowBattery")]
    pub low_battery: i32,
    #[serde(rename = "CriticalBattery")]
    pub critical_battery: i32,

    #[serde(rename = "EvApps")]
    pub ev_apps: bool,
    #[serde(rename = "DoNotDisturb")]
    pub do_not_disturb: bool,
    #[serde(rename = "NotifyShowText")]
    pub notify_show_text: bool,
    #[serde(rename = "AppNotifyMs")]
    pub app_notify_ms: i32,
    #[serde(rename = "NotifyMuted", deserialize_with = "null_default")]
    pub notify_muted: Vec<String>,

    #[serde(rename = "TimerPresets", deserialize_with = "null_default")]
    pub timer_presets: String,
    #[serde(rename = "TimerLastMinutes")]
    pub timer_last_minutes: i32,
    #[serde(rename = "TimerSound")]
    pub timer_sound: bool,
    /// The Timer page shows Focus (focus/break cycles) instead of a plain countdown.
    #[serde(rename = "TimerFocusMode")]
    pub timer_focus_mode: bool,
    #[serde(rename = "FocusMins")]
    pub focus_mins: i32,
    #[serde(rename = "BreakMins")]
    pub break_mins: i32,
    #[serde(rename = "LongBreakMins")]
    pub long_break_mins: i32,
    #[serde(rename = "FocusRounds")]
    pub focus_rounds: i32,
    /// Start the next focus/break phase on its own (off: it waits, paused, for a click).
    #[serde(rename = "FocusAutoNext")]
    pub focus_auto_next: bool,

    /// Weather on Home (Open-Meteo). Empty city = off, nothing is fetched.
    #[serde(rename = "WeatherCity", deserialize_with = "null_default")]
    pub weather_city: String,
    #[serde(rename = "WeatherFahrenheit")]
    pub weather_fahrenheit: bool,

    /// Remember text copies (in memory only) for the launcher's clipboard history.
    #[serde(rename = "ClipHistory")]
    pub clip_history: bool,

    #[serde(rename = "TodoMax")]
    pub todo_max: i32,
    #[serde(rename = "ShelfMax")]
    pub shelf_max: i32,
    #[serde(rename = "ShelfKeepAfterDrag")]
    pub shelf_keep_after_drag: bool,
    #[serde(rename = "ShelfCopyOnDrag")]
    pub shelf_copy_on_drag: bool,
    #[serde(rename = "ShelfDragMode", deserialize_with = "null_default")]
    pub shelf_drag_mode: String,

    #[serde(rename = "GameBest", deserialize_with = "null_default")]
    pub game_best: HashMap<String, i32>,
    #[serde(rename = "ShelfItems", deserialize_with = "null_default")]
    pub shelf_items: Vec<String>,

    #[serde(rename = "Palette", deserialize_with = "null_default")]
    pub palette: String,
    #[serde(rename = "CustomAccent", deserialize_with = "null_default")]
    pub custom_accent: String,
    #[serde(rename = "CustomAccent2", deserialize_with = "null_default")]
    pub custom_accent2: String,
    #[serde(rename = "TintHue")]
    pub tint_hue: f64,
    #[serde(rename = "TintStrength")]
    pub tint_strength: f64,
    #[serde(rename = "Depth")]
    pub depth: f64,

    #[serde(rename = "AiProvider", deserialize_with = "null_default")]
    pub ai_provider: String,
    #[serde(rename = "AiMethod", deserialize_with = "null_default")]
    pub ai_method: String,
    #[serde(rename = "AiModels", deserialize_with = "null_default")]
    pub ai_models: HashMap<String, String>,
    #[serde(rename = "AiKeys", deserialize_with = "null_default")]
    pub ai_keys: HashMap<String, String>,
    #[serde(rename = "Effort", deserialize_with = "null_default")]
    pub effort: String,
    #[serde(rename = "SystemPrompt", deserialize_with = "null_default")]
    pub system_prompt: String,

    #[serde(rename = "SearchEngine", deserialize_with = "null_default")]
    pub search_engine: String,
    #[serde(rename = "LaunchCounts", deserialize_with = "null_default")]
    pub launch_counts: HashMap<String, i32>,

    #[serde(rename = "WallpaperDir", deserialize_with = "null_default")]
    pub wallpaper_dir: String,
    #[serde(rename = "WallpaperFit")]
    pub wallpaper_fit: i32,
    #[serde(rename = "OnlineProvider", deserialize_with = "null_default")]
    pub online_provider: String,
    #[serde(rename = "OnlineSort")]
    pub online_sort: i32,
    #[serde(rename = "WallhavenKeyEnc", deserialize_with = "null_default")]
    pub wallhaven_key_enc: String,
    #[serde(rename = "WallhavenPurity")]
    pub wallhaven_purity: i32,

    /// Floating always-on-top To-do window (popped out of the island). Geometry is in logical
    /// px; x/y of -1 means "not placed yet" (the window picks a spot near the top-right).
    #[serde(rename = "TodoFloat")]
    pub todo_float: bool,
    #[serde(rename = "TodoFloatX")]
    pub todo_float_x: i32,
    #[serde(rename = "TodoFloatY")]
    pub todo_float_y: i32,
    #[serde(rename = "TodoFloatW")]
    pub todo_float_w: i32,
    #[serde(rename = "TodoFloatH")]
    pub todo_float_h: i32,
    /// The floating To-do is tucked into a tab on a screen edge (0 left, 1 right); x/y is the
    /// tab's top-left in logical px (re-snapped to the edge on load).
    #[serde(rename = "TodoTucked")]
    pub todo_tucked: bool,
    #[serde(rename = "TodoTuckEdge")]
    pub todo_tuck_edge: i32,
    #[serde(rename = "TodoTuckX")]
    pub todo_tuck_x: i32,
    #[serde(rename = "TodoTuckY")]
    pub todo_tuck_y: i32,
    #[serde(rename = "WallhavenBlurNsfw")]
    pub wallhaven_blur_nsfw: bool,
    #[serde(rename = "WallhavenPurityBits", deserialize_with = "null_default")]
    pub wallhaven_purity_bits: String,
    #[serde(rename = "WallhavenAtleast", deserialize_with = "null_default")]
    pub wallhaven_atleast: String,
    #[serde(rename = "WallhavenCategories", deserialize_with = "null_default")]
    pub wallhaven_categories: String,

    #[serde(rename = "Hotkeys", deserialize_with = "null_default")]
    pub hotkeys: HashMap<String, String>,
    #[serde(rename = "LinuxWinKeys")]
    pub linux_win_keys: bool,
    #[serde(rename = "WinTerminal", deserialize_with = "null_default")]
    pub win_terminal: String,
    #[serde(rename = "WinFiles", deserialize_with = "null_default")]
    pub win_files: String,
    #[serde(rename = "WinBrowser", deserialize_with = "null_default")]
    pub win_browser: String,
    #[serde(rename = "WinMoveFollow")]
    pub win_move_follow: bool,

    #[serde(rename = "LastPage", deserialize_with = "null_default")]
    pub last_page: String,
    #[serde(rename = "SetupDone")]
    pub setup_done: bool,
    #[serde(rename = "EasterEgg")]
    pub easter_egg: bool,
    #[serde(rename = "PageOrder", deserialize_with = "null_default")]
    pub page_order: Vec<String>,
    #[serde(rename = "HiddenPages", deserialize_with = "null_default")]
    pub hidden_pages: Vec<String>,
    #[serde(rename = "HomeTiles", deserialize_with = "null_default")]
    pub home_tiles: Vec<String>,
    #[serde(rename = "OpenTo")]
    pub open_to: i32,
    #[serde(rename = "HoverDelay")]
    pub hover_delay: i32,
    #[serde(rename = "AutoCheckUpdates")]
    pub auto_check_updates: bool,
    #[serde(rename = "UpdateNotified", deserialize_with = "null_default")]
    pub update_notified: String,
    #[serde(rename = "UpdatedFrom", deserialize_with = "null_default")]
    pub updated_from: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            user_name: String::new(),
            welcome: true,
            welcome_mode: 0,
            greeting_text: String::new(),
            last_welcome_boot: String::new(),
            anim_mode: 2,
            anim_custom: 1.0,
            springy: true,
            content_motion: true,
            extra_motion: false,
            shadows: true,
            renderer: 0,
            font: 3,
            font_custom: String::new(),
            size: 1,
            scale: 1.0,
            expanded_width: 420,
            offset_x: 0,
            offset_y: 0,
            style: 0,
            shape: 0,
            tint: 0,
            outline: 1,
            outline_width: 1.0,
            visibility: 1,
            show_when_idle: true,
            fullscreen_notch: true,
            fullscreen_quiet: true,
            idle_clock: true,
            clock_24h: true,
            clock_seconds: false,
            idle_date: true,
            clock_bubble: true,
            hover_expand: true,
            pause_on_hover: true,
            scroll_volume: true,
            invert_swipe: false,
            loop_pages: true,
            waveform: 1,
            ambient_media: true,
            osd_ms: 1600,
            system_ms: 3500,
            track_ms: 3000,
            ev_volume: true,
            ev_brightness: true,
            ev_charging: true,
            ev_low_battery: true,
            ev_network: true,
            ev_bluetooth: true,
            ev_display: true,
            ev_mic: true,
            ev_track: true,
            ev_privacy: true,
            privacy_dots: true,
            lyrics: false,
            lyrics_on_pill: true,
            lyrics_offsets: HashMap::new(),
            lyrics_delay: 0.0,
            caffeine: false,
            ev_clipboard: true,
            low_battery: 20,
            critical_battery: 10,
            ev_apps: true,
            do_not_disturb: false,
            notify_show_text: true,
            app_notify_ms: 5000,
            notify_muted: Vec::new(),
            timer_presets: "1, 5, 10, 15, 25, 45".to_string(),
            timer_last_minutes: 5,
            timer_sound: true,
            timer_focus_mode: false,
            focus_mins: 25,
            break_mins: 5,
            long_break_mins: 15,
            focus_rounds: 4,
            focus_auto_next: true,
            weather_city: String::new(),
            weather_fahrenheit: false,
            clip_history: true,
            todo_max: 20,
            shelf_max: 30,
            shelf_keep_after_drag: false,
            shelf_copy_on_drag: false,
            shelf_drag_mode: "copy".to_string(),
            game_best: HashMap::new(),
            shelf_items: Vec::new(),
            palette: "oled".to_string(),
            custom_accent: "#7aa2f7".to_string(),
            custom_accent2: "#bb9af7".to_string(),
            tint_hue: 0.64,
            tint_strength: 0.25,
            depth: 0.4,
            ai_provider: "claude".to_string(),
            ai_method: "auto".to_string(),
            ai_models: HashMap::new(),
            ai_keys: HashMap::new(),
            effort: "low".to_string(),
            system_prompt: DEFAULT_PROMPT.to_string(),
            search_engine: "google".to_string(),
            launch_counts: HashMap::new(),
            wallpaper_dir: String::new(),
            wallpaper_fit: 0,
            online_provider: "wallhaven".to_string(),
            online_sort: 0,
            wallhaven_key_enc: String::new(),
            wallhaven_purity: 0,
            todo_float: false,
            todo_float_x: -1,
            todo_float_y: -1,
            todo_float_w: 320,
            todo_float_h: 400,
            todo_tucked: false,
            todo_tuck_edge: 1,
            todo_tuck_x: -1,
            todo_tuck_y: -1,
            wallhaven_blur_nsfw: true,
            wallhaven_purity_bits: String::new(),
            wallhaven_atleast: "1920x1080".to_string(),
            wallhaven_categories: "111".to_string(),
            hotkeys: HashMap::new(),
            linux_win_keys: false,
            win_terminal: "wt.exe".to_string(),
            win_files: "explorer.exe".to_string(),
            win_browser: String::new(),
            win_move_follow: true,
            last_page: "home".to_string(),
            setup_done: false,
            easter_egg: false,
            page_order: Vec::new(),
            hidden_pages: Vec::new(),
            home_tiles: Vec::new(),
            open_to: 0,
            hover_delay: 260,
            auto_check_updates: true,
            update_notified: String::new(),
            updated_from: String::new(),
        }
    }
}

pub const DEFAULT_HOTKEYS: &[(&str, &str, &str)] = &[
    ("toggle", "Ctrl+Alt+I", "Open / close the island"),
    ("launcher", "Alt+Space", "Launcher (search apps)"),
    ("ai", "Ctrl+Alt+C", "AI chat"),
    ("todo", "Ctrl+Alt+T", "To-do"),
    ("timer", "Ctrl+Alt+Y", "Timer"),
    ("pauseTimer", "Ctrl+Alt+P", "Pause / resume timer"),
    ("system", "Ctrl+Alt+M", "System page"),
    ("shelf", "Ctrl+Alt+H", "Shelf"),
    ("wallpaper", "Ctrl+Alt+W", "Wallpaper picker"),
    ("dismiss", "Ctrl+Alt+D", "Dismiss event"),
    ("settings", "Ctrl+Alt+S", "Settings"),
];

impl AppSettings {
    pub fn anim_scale(&self) -> f64 {
        match self.anim_mode {
            0 => 0.0,
            1 => 0.65,
            2 => 1.0,
            3 => 1.35,
            _ => self.anim_custom.max(0.1),
        }
    }

    pub fn normalize(&mut self) {
        self.focus_mins = self.focus_mins.clamp(1, 180);
        self.break_mins = self.break_mins.clamp(1, 60);
        self.long_break_mins = self.long_break_mins.clamp(0, 90);
        self.focus_rounds = self.focus_rounds.clamp(1, 12);
        self.lyrics_delay = if self.lyrics_delay.is_finite() {
            ((self.lyrics_delay * 20.0).round() / 20.0).clamp(-5.0, 5.0)
        } else {
            0.0
        };
        if self.system_prompt.is_empty()
            || self
                .system_prompt
                .starts_with("Kamu adalah asisten di dalam Dynamic Island Windows.")
        {
            self.system_prompt = DEFAULT_PROMPT.to_string();
        }
        if self.wallhaven_categories.len() != 3
            || !self.wallhaven_categories.chars().all(|c| c == '0' || c == '1')
            || !self.wallhaven_categories.contains('1')
        {
            self.wallhaven_categories = "111".to_string();
        }
        if !["wallhaven", "konachan", "picsum", "bing"].contains(&self.online_provider.as_str()) {
            self.online_provider = "wallhaven".to_string();
        }
        let max_sort = match self.online_provider.as_str() {
            "wallhaven" => 3,
            "konachan" => 2,
            "picsum" => 1,
            _ => 0,
        };
        self.online_sort = self.online_sort.clamp(0, max_sort);
        if self.wallhaven_atleast.trim().is_empty() {
            self.wallhaven_atleast = "1920x1080".to_string();
        }
        if self.palette.trim().is_empty() {
            self.palette = "oled".to_string();
        }
        if self.ai_provider.trim().is_empty() {
            self.ai_provider = "claude".to_string();
        }
        if self.ai_method.trim().is_empty() {
            self.ai_method = "auto".to_string();
        }
        if self.effort.trim().is_empty() {
            self.effort = "low".to_string();
        }
        if self.search_engine.trim().is_empty() {
            self.search_engine = "google".to_string();
        }
        if self.last_page.trim().is_empty() {
            self.last_page = "home".to_string();
        }
        if self.shelf_drag_mode != "move" && self.shelf_drag_mode != "copy" {
            self.shelf_drag_mode = "copy".to_string();
        }
        for &(id, def_combo, _) in DEFAULT_HOTKEYS {
            if !self.hotkeys.contains_key(id) {
                self.hotkeys.insert(id.to_string(), def_combo.to_string());
            }
        }
        if self.wallpaper_dir.is_empty() {
            let pics = pictures_dir();
            let sub = pics.join("Wallpapers");
            self.wallpaper_dir = if sub.is_dir() {
                sub.to_string_lossy().into_owned()
            } else {
                pics.to_string_lossy().into_owned()
            };
        }
        self.shelf_items.retain(|p| {
            let path = Path::new(p);
            path.is_file() || path.is_dir()
        });
    }

    /// Supports `--ipc set <field> <value>` using JSON round-trip on single field.
    pub fn set_by_name(&mut self, field: &str, raw_val: &str) -> bool {
        let Ok(mut val) = serde_json::to_value(&*self) else {
            return false;
        };
        let Some(obj) = val.as_object_mut() else {
            return false;
        };
        let Some(key) = obj
            .keys()
            .find(|k| k.eq_ignore_ascii_case(field))
            .cloned()
        else {
            return false;
        };
        let new_json_val = match obj.get(&key) {
            Some(serde_json::Value::Bool(_)) => {
                let b = matches!(
                    raw_val.trim().to_ascii_lowercase().as_str(),
                    "true" | "1" | "on" | "yes"
                );
                serde_json::Value::Bool(b)
            }
            Some(serde_json::Value::Number(n)) => {
                if n.is_i64() {
                    let Ok(i) = raw_val.trim().parse::<i64>() else {
                        return false;
                    };
                    serde_json::Value::from(i)
                } else {
                    let Ok(f) = raw_val.trim().parse::<f64>() else {
                        return false;
                    };
                    serde_json::Value::from(f)
                }
            }
            Some(serde_json::Value::String(_)) => serde_json::Value::String(raw_val.to_string()),
            _ => return false,
        };
        obj.insert(key, new_json_val);
        if let Ok(mut updated) = serde_json::from_value::<AppSettings>(val) {
            updated.normalize();
            *self = updated;
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TodoItem {
    #[serde(rename = "Text", deserialize_with = "null_default")]
    pub text: String,
    #[serde(rename = "Done")]
    pub done: bool,
    #[serde(rename = "Created")]
    pub created: i64,
}

impl Default for TodoItem {
    fn default() -> Self {
        Self {
            text: String::new(),
            done: false,
            created: dotnet_now_ticks(),
        }
    }
}

const DOTNET_UNIX_EPOCH_TICKS: i64 = 621_355_968_000_000_000;

pub fn dotnet_now_ticks() -> i64 {
    let now = Local::now();
    let local_naive = now.naive_local();
    let secs = local_naive.and_utc().timestamp();
    let nanos = local_naive.and_utc().timestamp_subsec_nanos() as i64;
    DOTNET_UNIX_EPOCH_TICKS + secs * 10_000_000 + nanos / 100
}

impl TodoItem {
    pub fn new(text: String) -> Self {
        Self {
            text,
            done: false,
            created: dotnet_now_ticks(),
        }
    }

    pub fn age_label(&self) -> String {
        if self.created <= 0 {
            return String::new();
        }
        let now_ticks = dotnet_now_ticks();
        let diff_secs = ((now_ticks - self.created) / 10_000_000).max(0);
        if diff_secs < 60 {
            "now".to_string()
        } else if diff_secs < 3600 {
            format!("{}m", diff_secs / 60)
        } else if diff_secs < 86_400 {
            format!("{}h", diff_secs / 3600)
        } else if diff_secs < 7 * 86_400 {
            format!("{}d", diff_secs / 86_400)
        } else {
            let unix_secs = (self.created - DOTNET_UNIX_EPOCH_TICKS) / 10_000_000;
            if let Some(dt) = chrono::DateTime::from_timestamp(unix_secs, 0) {
                let months = [
                    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov",
                    "Dec",
                ];
                let m = months.get((dt.month0()) as usize).copied().unwrap_or("Jan");
                format!("{} {}", m, dt.day())
            } else {
                format!("{}d", diff_secs / 86_400)
            }
        }
    }
}

pub struct Store {
    pub s: AppSettings,
    pub todos: Vec<TodoItem>,
    pub first_run: bool,
    pub exe_path: PathBuf,
}

impl Store {
    pub fn load() -> Self {
        let dir = data_dir();
        let _ = fs::create_dir_all(&dir);
        let settings_path = dir.join("settings.json");
        let todos_path = dir.join("todos.json");

        let mut first_run = false;
        let mut s = if settings_path.exists() {
            match read_json::<AppSettings>(&settings_path) {
                Some(loaded) => loaded,
                None => AppSettings::default(),
            }
        } else {
            first_run = true;
            AppSettings::default()
        };
        s.normalize();

        let todos = if todos_path.exists() {
            read_json::<Vec<TodoItem>>(&todos_path).unwrap_or_default()
        } else {
            Vec::new()
        };

        let exe_path = env::current_exe().unwrap_or_else(|_| PathBuf::from("DynamicIsland.exe"));

        let _ = chrono::Local::now().hour(); // warm up local tz
        Self {
            s,
            todos,
            first_run,
            exe_path,
        }
    }

    pub fn save_settings(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.s) {
            write_atomic(&data_dir().join("settings.json"), json.as_bytes());
        }
    }

    pub fn save_todos(&self) {
        if let Ok(json) = serde_json::to_string(&self.todos) {
            write_atomic(&data_dir().join("todos.json"), json.as_bytes());
        }
    }
}

pub fn strip_bom(s: &str) -> &str {
    s.trim_start_matches('\u{feff}')
}

pub fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let raw = fs::read_to_string(path).ok()?;
    match serde_json::from_str::<T>(strip_bom(&raw)) {
        Ok(v) => Some(v),
        Err(e) => {
            log_write(&format!("json parse {}: {}", path.display(), e));
            None
        }
    }
}

pub fn write_atomic(path: &Path, data: &[u8]) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, data).is_err() {
        return;
    }
    unsafe {
        let src = to_wide(&tmp);
        let dst = to_wide(path);
        if MoveFileExW(
            PCWSTR(src.as_ptr()),
            PCWSTR(dst.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .is_err()
        {
            let _ = fs::rename(&tmp, path);
        }
    }
}

pub fn to_wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

pub fn to_wide_str(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// DPAPI CurrentUser encryption + Base64 (same format as v1's .NET `ProtectedData.Protect(..., CurrentUser)`, so saved keys carry over).
pub fn protect(plain: &str) -> String {
    let trimmed = plain.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut bytes = trimmed.as_bytes().to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if CryptProtectData(
            &in_blob,
            PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .is_err()
        {
            return String::new();
        }
        let out_slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let encoded = base64::engine::general_purpose::STANDARD.encode(out_slice);
        let _ = LocalFree(HLOCAL(out_blob.pbData as *mut _));
        encoded
    }
}

/// DPAPI CurrentUser decryption (reads keys saved by v1 as well).
pub fn unprotect(enc: &str) -> String {
    let trimmed = enc.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let Ok(mut bytes) = base64::engine::general_purpose::STANDARD.decode(trimmed) else {
        return String::new();
    };
    if bytes.is_empty() {
        return String::new();
    }
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if CryptUnprotectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .is_err()
        {
            return String::new();
        }
        let out_slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let plain = String::from_utf8_lossy(out_slice).into_owned();
        let _ = LocalFree(HLOCAL(out_blob.pbData as *mut _));
        plain
    }
}

pub fn pictures_dir() -> PathBuf {
    if let Some(home) = env::var_os("USERPROFILE") {
        let p = PathBuf::from(home).join("Pictures");
        if p.exists() {
            return p;
        }
    }
    PathBuf::from(".")
}

pub fn is_startup() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let mut size = 0u32;
        let ok = RegQueryValueExW(
            hkey,
            w!("DynamicIsland"),
            None,
            None,
            None,
            Some(&mut size),
        )
        .is_ok()
            && size > 2;
        let _ = RegCloseKey(hkey);
        ok
    }
}

pub fn set_startup(on: bool, exe: Option<&Path>) {
    unsafe {
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return;
        }
        if on {
            let target = exe
                .map(|p| p.to_path_buf())
                .or_else(|| env::current_exe().ok())
                .unwrap_or_else(|| PathBuf::from("DynamicIsland.exe"));
            let val = format!("\"{}\" --silent", target.display());
            let wide = to_wide_str(&val);
            let bytes =
                std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            let _ = RegSetValueExW(hkey, w!("DynamicIsland"), 0, REG_SZ, Some(bytes));
        } else {
            let _ = RegDeleteValueW(hkey, w!("DynamicIsland"));
        }
        let _ = RegCloseKey(hkey);
    }
}
