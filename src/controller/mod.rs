// Core Application Controller bridging all Rust Windows services & persistence with the Qt 6 QML UI.

pub mod actions;

use crate::ai::{
    brand_color, cli_name, friendly_model_name, key_for, key_hint, provider_label, reset_text,
    static_models, AiService, UsageInfo, AI_PROVIDERS,
};
use crate::app_info::{data_dir, REPO, VERSION};
use crate::games::GamesState;
use crate::gfx::{file_icon, shell_thumb};
use crate::installer;
use crate::launcher::{
    current_wallpaper_path, current_wallpaper_seed, list_local_wallpapers, load_local_wall_thumb,
    online_label, online_searchable, online_sorts, purity_bits, AppIndex, LaunchResult, OnlineWall,
    ONLINE_PROVIDERS,
};
use crate::markdown::{markdown_to_json, MdStyle};
use crate::physics::{fmt_bytes, fmt_seconds};
use crate::qt::{self, QtHandler, SliceId};
use crate::services::audio::AudioService;
use crate::services::brightness::BrightnessService;
use crate::services::hotkeys::{
    check_fullscreen_and_overlap, primary_monitor_rects, HotkeyManager, MouseOutsideHook,
    WindowTopologyWatcher,
};
use crate::services::media::{MediaService, MediaSnapshot};
use crate::services::net_bt::{start_network_monitor, BluetoothService};
use crate::services::notify::NotifyService;
use crate::services::power_sys::{query_battery, BatteryInfo, SystemStats};
use crate::services::winkeys::WinKeysManager;
use crate::services::{AppEvent, EventSink};
use crate::store::{is_startup, to_wide_str, Store, DEFAULT_HOTKEYS, DEFAULT_PROMPT};
use crate::theme::{Color, Palette, ThemeTokens, RAINBOW};
use crate::updater::{UpdateState, Updater};
use crate::win_msg::WinMsgHost;

use chrono::{Local, Timelike};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowRect, GetWindowThreadProcessId,
    SetForegroundWindow, WindowFromPoint, SM_CMONITORS,
};

pub const ALL_PAGES: &[&str] = &[
    "home", "media", "ai", "timer", "todo", "shelf", "system", "games",
];

pub const HOME_SHORTCUT_CATALOG: &[(&str, &str, &str)] = &[
    ("search", "search", "Search"),
    ("caffeine", "caffeine", "Caffeine"),
    ("walls", "walls", "Wallpapers"),
    ("timer", "timer", "Timer"),
    ("settings", "settings", "Settings"),
    ("ai", "ai", "AI"),
    ("todo", "todo", "To-do"),
    ("shelf", "shelf", "Shelf"),
    ("system", "system", "System"),
    ("games", "games", "Games"),
    ("media", "media", "Media"),
];

pub const PRI_URGENT: i32 = 100;
pub const PRI_DROP: i32 = 99;
pub const PRI_OSD: i32 = 80;
pub const PRI_CHARGING: i32 = 75;
pub const PRI_SYSTEM: i32 = 70;
pub const PRI_NOTIFICATION: i32 = 60;
pub const PRI_TRACK: i32 = 40;

/// How long a pause keeps the music on the closed pill before the island goes back to normal
/// (long enough to ride out the "paused" blip some players send between tracks).
pub const MEDIA_PAUSE_GRACE: Duration = Duration::from_secs(2);
/// How often Home's weather is refreshed, and how soon after a failed fetch it tries again.
pub const WEATHER_REFRESH: Duration = Duration::from_secs(20 * 60);
pub const WEATHER_RETRY: Duration = Duration::from_secs(4 * 60);
/// Lyrics light up this much before their time stamp: a line that appears a beat early reads as in
/// time, one that is late reads as lagging (the Media page uses the same lead).
pub const LYRIC_LEAD_SECS: f64 = 0.3;
/// Text size of the line on the closed pill (`LyricTicker` in ClosedPill.qml); sizes the pill.
pub const PILL_LYRIC_PX: f64 = 12.0;

#[derive(Clone, Debug)]
pub enum ToastAction {
    None,
    OpenPage(&'static str),
    OpenApp { aumid: String, app: String },
    OpenSettings(&'static str),
    StopAlarm,
}

#[derive(Clone, Debug)]
pub struct ToastEvent {
    pub key: String,
    pub kind: String, // "system" | "osd" | "charging" | "track" | "notify" | "welcome" | "drop"
    pub priority: i32,
    pub queueable: bool,
    pub duration_ms: u64, // 0 = persistent until dismissed
    pub glyph: String,
    pub accent: String,
    pub title: String,
    pub subtitle: String,
    pub body: String,
    pub app_name: String,
    pub value: f64, // 0..1 for OSD/charging
    pub value_text: String,
    pub interactive_slider: String, // "" | "volume" | "brightness"
    pub icon_url: String,
    pub count: i32,
    pub started_at: Instant,
    pub remain_ms: u64,
    pub click_action: ToastAction,
}

/// One phase of a Focus session (Timer page → Focus).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusPhase {
    Focus,
    Break,
    LongBreak,
}

impl FocusPhase {
    pub fn key(self) -> &'static str {
        match self {
            FocusPhase::Focus => "focus",
            FocusPhase::Break => "break",
            FocusPhase::LongBreak => "long",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            FocusPhase::Focus => "Focus",
            FocusPhase::Break => "Break",
            FocusPhase::LongBreak => "Long break",
        }
    }
}

/// A running Focus session: focus / short break rounds, then a long break. The countdown itself is
/// the ordinary `TimerState` countdown; this only says which phase it is.
#[derive(Clone, Debug)]
pub struct FocusSession {
    pub phase: FocusPhase,
    /// 1-based round being worked on (a break belongs to the round before it)
    pub round: i32,
    pub rounds: i32,
}

impl FocusSession {
    /// The phase after this one: focus → break → next round's focus …; the last focus is followed
    /// by the long break (if there is one), and after that the session is over (`None`).
    pub fn next(&self, long_break: bool) -> Option<FocusSession> {
        let (phase, round) = match self.phase {
            FocusPhase::Focus if self.round >= self.rounds => {
                if !long_break {
                    return None;
                }
                (FocusPhase::LongBreak, self.round)
            }
            FocusPhase::Focus => (FocusPhase::Break, self.round),
            FocusPhase::Break => (FocusPhase::Focus, self.round + 1),
            FocusPhase::LongBreak => return None,
        };
        Some(FocusSession {
            phase,
            round,
            rounds: self.rounds,
        })
    }
}

pub struct TimerState {
    pub running: bool,
    /// Set while the countdown is a phase of a Focus session.
    pub focus: Option<FocusSession>,
    pub paused: bool,
    pub total_secs: f64,
    pub rem_secs: f64,
    pub last_tick: Instant,
    pub setup_mins: i32,
}

impl TimerState {
    pub fn new(last_mins: i32) -> Self {
        Self {
            running: false,
            focus: None,
            paused: false,
            total_secs: 0.0,
            rem_secs: 0.0,
            last_tick: Instant::now(),
            setup_mins: last_mins.clamp(1, 600),
        }
    }

    /// When the countdown ends, on the wall clock. Each tick moves `last_tick` forward and
    /// `rem_secs` down by the same amount, so their sum is the same instant on every push. (Adding
    /// the remaining time rounded up to whole seconds to "now" instead shifted the result by up to
    /// a second from push to push: an end close to a minute boundary flickered 19:30 ↔ 19:29.)
    pub fn ends_at(&self) -> chrono::DateTime<Local> {
        let end = self.last_tick + Duration::from_secs_f64(self.rem_secs.max(0.0));
        let left = end.saturating_duration_since(Instant::now());
        Local::now() + chrono::Duration::from_std(left).unwrap_or_else(|_| chrono::Duration::zero())
    }
}

pub struct WallpaperState {
    pub tab: String, // "local" | "online"
    pub current_path: String,
    pub local_files: Vec<String>,
    pub local_gen: u32,
    pub online_gen: u32,
    pub online_page: usize,
    pub online_query: String,
    pub online_items: Vec<OnlineWall>,
    pub online_has_more: bool,
    pub online_loading: bool,
    pub online_error: String,
    pub download_prog: HashMap<String, f64>,
}

pub struct AppController {
    pub store: Store,
    pub sink: EventSink,
    pub rx: Receiver<AppEvent>,
    pub silent_start: bool,

    pub msg_host: Option<WinMsgHost>,
    pub island_hwnd: HWND,
    pub aux_hwnds: HashMap<String, HWND>,
    pub prev_foreground: HWND,

    // Services
    pub audio: Option<AudioService>,
    pub brightness: Option<BrightnessService>,
    pub media_svc: Option<MediaService>,
    /// Live audio spectrum for the equalizer bars (runs only while bars are visible)
    pub visualizer: Option<crate::services::visualizer::Visualizer>,
    pub bt_svc: Option<BluetoothService>,
    pub notify_svc: Option<NotifyService>,
    pub hotkeys: HotkeyManager,
    pub winkeys: Option<WinKeysManager>,
    pub mouse_hook: Option<MouseOutsideHook>,
    pub topo_watcher: Option<WindowTopologyWatcher>,
    pub sys_stats: SystemStats,
    pub apps: AppIndex,
    pub ai: Option<AiService>,
    pub updater: Option<Updater>,
    pub games: GamesState,

    // Live UI & Shell State
    pub wall_seed: Color,
    pub expanded: bool,
    pub pinned: bool,
    pub hovered: bool,
    pub overlay: String, // "" | "launcher" | "wallpaper"
    pub current_page: String,
    pub transient_page: Option<String>,
    pub shelf_on_next_open: bool,
    /// Files are being dragged over the island (blocks hover-open so a drop lands on the Shelf).
    pub drag_files_active: bool,
    pub ai_big: bool,

    pub fullscreen: bool,
    pub fs_override: Option<bool>,
    pub window_overlap: bool,
    pub mini_peek: bool,
    pub mini_reveal: bool,
    pub mini_dwell_since: Option<Instant>,
    pub mini_peek_hold_until: Option<Instant>,

    pub caffeine: bool,
    pub dnd_missed: u32,
    pub party_until: Option<Instant>,
    /// Debounced settings.json write (set while a slider is being dragged).
    pub settings_save_due: Option<Instant>,
    pub party_seed: i32,

    // Events & Toasts
    pub active_toast: Option<ToastEvent>,
    pub toast_queue: Vec<ToastEvent>,
    pub suppress_osd_until: Instant,
    pub suppress_clip_until: Instant,
    pub last_clip_at: Instant,

    // Media & Audio & Battery
    pub media: MediaSnapshot,
    pub media_init: bool,
    pub last_track_key: String,
    pub media_paused_at: Option<Instant>,
    pub media_art_rev: u64,
    pub event_icon_rev: u64,
    pub battery: BatteryInfo,
    pub last_ac_online: Option<bool>,
    pub low_batt_warned: bool,
    pub crit_batt_warned: bool,

    // Timer
    pub timer: TimerState,

    // AI Streaming & Metadata
    pub ai_thinking: bool,
    /// "Check status again" in Settings: true while the CLI probes run, then the time they finished.
    pub ai_status_checking: bool,
    pub ai_status_checked_at: String,
    /// The floating To-do window is being opened by the pop-out button (so it flies out of the
    /// island) rather than restored at startup (so it just fades in).
    pub todo_float_from_island: bool,
    /// Bumped to make the floating To-do window come forward (asked for while it's popped out).
    pub todo_float_ping: u32,
    pub ai_stream_buf: String,
    pub ai_last_stream_push: Instant,
    pub ai_models_cache: HashMap<String, Vec<(String, String)>>,
    pub ai_usage_cache: HashMap<String, UsageInfo>,
    pub ai_pending_images: Vec<String>,
    pub ai_error: String,

    // Launcher & Wallpapers
    pub launcher_query: String,
    pub launcher_sel: usize,
    pub launcher_results: Vec<LaunchResult>,
    /// Recent text copies, newest first (memory only; the launcher shows and pastes them)
    pub clips: crate::clipboard::ClipHistory,
    /// the Shelf slice's file part, rebuilt only when the files change (thumbnails are slow)
    pub shelf_files: Value,
    pub wall: WallpaperState,

    // Auxiliary Windows
    pub settings_open: bool,
    pub settings_section: String,
    pub wizard_open: bool,
    pub wizard_step: i32,
    pub notify_status: String,

    // Periodic Schedulers
    pub start_instant: Instant,
    pub welcome_checked: bool,
    pub last_clock_str: String,
    pub last_stats_at: Instant,
    /// Throttles Home's now-playing progress pushes (the whole island slice) to ~4 Hz.
    pub last_home_media_push: Instant,
    /// Home weather: the last reading, when to fetch next, whether a fetch is out, its error
    pub weather: Option<crate::weather::WeatherNow>,
    pub weather_due: Instant,
    pub weather_loading: bool,
    pub weather_error: String,
    pub weather_gen: u32,
    pub weather_fetched_at: Option<std::time::SystemTime>,
    /// Apps using the camera / microphone right now (privacy dots); None until the first reading
    pub privacy: Option<crate::services::privacy::PrivacyState>,
    /// Media page lyrics: the song they're for ("title|artist"), what was found, fetch bookkeeping
    pub lyrics_key: String,
    pub lyrics: Option<crate::lyrics::Lyrics>,
    pub lyrics_state: &'static str,
    pub lyrics_error: String,
    pub lyrics_gen: u32,
    pub lyrics_loading: bool,
    pub lyrics_due: Option<Instant>,
    /// when the song that is on now started being followed (the lookup waits a little for its length)
    pub lyrics_key_at: Instant,
    /// songs already looked up this session (a replayed song isn't asked for again)
    pub lyrics_cache: HashMap<String, Option<crate::lyrics::Lyrics>>,
    /// Lyrics on the closed pill: the line shown (index into the synced lines; None = the title),
    /// a counter bumped on every change (the pill rolls to the new line on it), and how wide this
    /// song's lines usually are (sizes the pill once per song, not per line)
    pub pill_lyric: Option<usize>,
    pub pill_lyric_seq: u32,
    pub lyrics_text_w: f64,
    /// Current bridge tick interval (adaptive: fast while something is on screen, slow when idle)
    pub tick_ms: i32,
    /// Countdown push throttle: last whole second shown and when the timer was last pushed
    pub timer_shown_sec: i64,
    pub timer_pushed_at: Instant,
    pub last_batt_at: Instant,
    pub last_fs_at: Instant,
    pub interactive_rect_logical: (f64, f64, f64, f64),
}

impl AppController {
    pub fn new(store: Store, silent_start: bool) -> Self {
        let (tx, rx) = mpsc::channel::<AppEvent>();
        let sink = EventSink::new(tx);
        let setup_mins = store.s.timer_last_minutes;
        let now = Instant::now();
        let wall_seed = current_wallpaper_seed();
        let cur_wall = current_wallpaper_path();
        let batt = query_battery();

        Self {
            store,
            sink,
            rx,
            silent_start,
            msg_host: None,
            island_hwnd: HWND::default(),
            aux_hwnds: HashMap::new(),
            prev_foreground: HWND::default(),
            audio: None,
            brightness: None,
            media_svc: None,
            visualizer: None,
            bt_svc: None,
            notify_svc: None,
            hotkeys: HotkeyManager::new(),
            winkeys: None,
            mouse_hook: None,
            topo_watcher: None,
            sys_stats: SystemStats::new(),
            apps: AppIndex::new(),
            ai: None,
            updater: None,
            games: GamesState::new(),
            wall_seed,
            expanded: false,
            pinned: false,
            hovered: false,
            overlay: String::new(),
            current_page: "home".to_string(),
            transient_page: None,
            shelf_on_next_open: false,
            drag_files_active: false,
            ai_big: false,
            fullscreen: false,
            fs_override: None,
            window_overlap: false,
            mini_peek: false,
            mini_reveal: false,
            mini_dwell_since: None,
            mini_peek_hold_until: None,
            caffeine: false,
            dnd_missed: 0,
            party_until: None,
            settings_save_due: None,
            party_seed: 1,
            active_toast: None,
            toast_queue: Vec::new(),
            suppress_osd_until: now,
            suppress_clip_until: now,
            last_clip_at: now,
            media: MediaSnapshot::default(),
            media_init: false,
            last_track_key: String::new(),
            media_paused_at: None,
            media_art_rev: 0,
            event_icon_rev: 0,
            battery: batt,
            last_ac_online: Some(batt.ac_online),
            low_batt_warned: false,
            crit_batt_warned: false,
            timer: TimerState::new(setup_mins),
            ai_thinking: false,
            ai_status_checking: false,
            ai_status_checked_at: String::new(),
            todo_float_from_island: false,
            todo_float_ping: 0,
            ai_stream_buf: String::new(),
            ai_last_stream_push: now,
            ai_models_cache: HashMap::new(),
            ai_usage_cache: HashMap::new(),
            ai_pending_images: Vec::new(),
            ai_error: String::new(),
            launcher_query: String::new(),
            launcher_sel: 0,
            launcher_results: Vec::new(),
            clips: crate::clipboard::ClipHistory::new(),
            shelf_files: json!({}),
            wall: WallpaperState {
                tab: "local".to_string(),
                current_path: cur_wall,
                local_files: Vec::new(),
                local_gen: 0,
                online_gen: 0,
                online_page: 1,
                online_query: String::new(),
                online_items: Vec::new(),
                online_has_more: false,
                online_loading: false,
                online_error: String::new(),
                download_prog: HashMap::new(),
            },
            settings_open: false,
            settings_section: "general".to_string(),
            wizard_open: false,
            wizard_step: 0,
            notify_status: "checking".to_string(),
            start_instant: now,
            welcome_checked: false,
            last_clock_str: String::new(),
            last_stats_at: now,
            last_home_media_push: now,
            weather: None,
            // a few seconds after start: not in the way of the first frames
            weather_due: now + Duration::from_secs(4),
            weather_loading: false,
            weather_error: String::new(),
            weather_gen: 0,
            weather_fetched_at: None,
            privacy: None,
            lyrics_key: String::new(),
            lyrics: None,
            lyrics_state: "off",
            lyrics_error: String::new(),
            lyrics_gen: 0,
            lyrics_loading: false,
            lyrics_due: None,
            lyrics_key_at: now,
            lyrics_cache: HashMap::new(),
            pill_lyric: None,
            pill_lyric_seq: 0,
            lyrics_text_w: 0.0,
            tick_ms: 50,
            timer_shown_sec: -1,
            timer_pushed_at: now,
            last_batt_at: now,
            last_fs_at: now,
            interactive_rect_logical: (0.0, 0.0, 260.0, 48.0),
        }
    }

    pub fn tokens(&self) -> ThemeTokens {
        let p = Palette::resolve(&self.store.s, self.wall_seed);
        ThemeTokens::from_palette(&p)
    }

    pub fn ui_font_family(&self) -> String {
        match self.store.s.font {
            0 => "Inter".to_string(),
            1 => "Segoe UI".to_string(),
            2 => {
                let c = self.store.s.font_custom.trim();
                if c.is_empty() {
                    "Segoe UI".to_string()
                } else {
                    c.to_string()
                }
            }
            _ => "JetBrainsMono Nerd Font".to_string(),
        }
    }

    pub fn ordered_pages(&self, include_hidden: bool) -> Vec<String> {
        let mut res = Vec::new();
        for k in &self.store.s.page_order {
            if ALL_PAGES.contains(&k.as_str()) && !res.contains(k) {
                res.push(k.clone());
            }
        }
        for &k in ALL_PAGES {
            let ks = k.to_string();
            if !res.contains(&ks) {
                res.push(ks);
            }
        }
        if !include_hidden {
            let has_media_ses = self.media.has_session;
            res.retain(|k| {
                if k == "home" {
                    return true;
                }
                // popped out into its own window: the island gets it back when that closes
                if k == "todo" && self.store.s.todo_float {
                    return false;
                }
                if self.transient_page.as_deref() == Some(k.as_str()) {
                    return true;
                }
                if k == "media" && !has_media_ses {
                    return false;
                }
                !self.store.s.hidden_pages.contains(k)
            });
        }
        res
    }

    pub fn active_home_shortcuts(&self) -> Vec<String> {
        if self.store.s.home_tiles.is_empty() {
            return ["search", "caffeine", "walls", "timer", "settings"]
                .into_iter()
                .map(String::from)
                .collect();
        }
        let mut out = Vec::new();
        for id in &self.store.s.home_tiles {
            if HOME_SHORTCUT_CATALOG.iter().any(|(k, _, _)| k == id) && !out.contains(id) {
                out.push(id.clone());
                if out.len() >= 5 {
                    break;
                }
            }
        }
        if out.is_empty() {
            out.push("search".to_string());
        }
        out
    }

    pub fn size_metrics(&self) -> (f64, f64, f64, f64, f64) {
        // (PH, IdleW, ActW, PeekW, PeekH)
        match self.store.s.size {
            0 => (30.0, 112.0, 224.0, 320.0, 40.0),
            2 => (40.0, 150.0, 280.0, 370.0, 50.0),
            _ => (34.0, 128.0, 248.0, 340.0, 44.0),
        }
    }

    /// Music owns the closed pill only while it plays. Paused or stopped, the island goes back to
    /// normal after a short grace (some players report a pause for a moment between tracks, which
    /// shouldn't flicker the pill); the song stays on Home's "Now" card to resume from.
    pub fn music_active_on_pill(&self, now: Instant) -> bool {
        if !self.media.has_session || !self.media.has_media {
            return false;
        }
        if self.media.playing {
            return true;
        }
        self.media_paused_at
            .map(|at| now.saturating_duration_since(at) < MEDIA_PAUSE_GRACE)
            .unwrap_or(false)
    }

    /// Run the live audio capture only while equalizer bars are on screen and music plays:
    /// the closed pill in media / dual mode, or the open Media page. "Off" waveform disables it;
    /// "Reduced" posts at a calmer rate.
    fn update_visualizer(&self, now: Instant) {
        let Some(viz) = &self.visualizer else { return };
        let mode = self.store.s.waveform; // 0 Full · 1 Reduced · 2 Off
        let pill_bars = !self.expanded
            && self.overlay.is_empty()
            && self.active_toast.is_none()
            && !(self.want_mini() && !self.mini_reveal)
            && self.music_active_on_pill(now);
        let page_bars = self.expanded && self.overlay.is_empty() && self.current_page == "media";
        let wanted = mode != 2 && self.media.playing && (pill_bars || page_bars);
        viz.set_wanted(wanted, if mode == 0 { 33 } else { 70 });
    }

    pub fn want_mini(&self) -> bool {
        if self.expanded || !self.overlay.is_empty() {
            return false;
        }
        if let Some(ev) = &self.active_toast {
            if !self.fullscreen || !self.store.s.fullscreen_quiet || ev.priority > PRI_TRACK {
                return false;
            }
        }
        if self.fullscreen {
            return self.store.s.fullscreen_notch;
        }
        match self.store.s.visibility {
            1 => self.window_overlap,
            2 => true,
            _ => false,
        }
    }

    // ========================================================================
    // Push State Slices to QML
    // ========================================================================

    pub fn push_all_slices(&mut self) {
        self.push_theme();
        self.push_settings();
        self.push_media();
        self.push_timer();
        self.push_todos();
        self.push_shelf();
        self.push_stats();
        self.push_ai();
        self.push_games();
        self.push_launcher();
        self.push_wallpapers();
        self.push_active_event();
        self.push_windows();
        self.push_island();
        self.push_lyrics();
        qt::sync_tray(self.store.s.do_not_disturb, self.caffeine);
    }

    pub fn push_theme(&self) {
        let p = Palette::resolve(&self.store.s, self.wall_seed);
        let t = ThemeTokens::from_palette(&p);
        let (fill0, fill1) = crate::theme::ThemeState::fill_stops(&p, self.store.s.tint);
        let (out0, out1) = crate::theme::ThemeState::outline_stops(&p, self.store.s.outline);

        let mut cards = Vec::new();
        let wall_p = Palette::make_wallpaper(self.wall_seed);
        cards.push(json!({
            "key": "wallpaper",
            "label": "Wallpaper",
            "island": wall_p.island.to_qml(),
            "surface": wall_p.surface.to_qml(),
            "raised": wall_p.raised.to_qml(),
            "accent": wall_p.accent.to_qml(),
            "text": wall_p.text.to_qml(),
        }));
        for bp in Palette::builtins() {
            cards.push(json!({
                "key": bp.key,
                "label": bp.label,
                "island": bp.island.to_qml(),
                "surface": bp.surface.to_qml(),
                "raised": bp.raised.to_qml(),
                "accent": bp.accent.to_qml(),
                "text": bp.text.to_qml(),
            }));
        }
        let cust_p = Palette::make_custom(
            &self.store.s.custom_accent,
            &self.store.s.custom_accent2,
            self.store.s.tint_hue,
            self.store.s.tint_strength,
            self.store.s.depth,
        );
        cards.push(json!({
            "key": "custom",
            "label": "Custom",
            "island": cust_p.island.to_qml(),
            "surface": cust_p.surface.to_qml(),
            "raised": cust_p.raised.to_qml(),
            "accent": cust_p.accent.to_qml(),
            "text": cust_p.text.to_qml(),
        }));

        let rainbow_hex: Vec<String> = RAINBOW.iter().map(|c| c.to_qml()).collect();

        qt::set_slice(
            SliceId::Theme,
            &json!({
                "paletteKey": self.store.s.palette,
                "island": t.island.to_qml(),
                "surface": t.surface.to_qml(),
                "raised": t.raised.to_qml(),
                "hover": t.hover.to_qml(),
                "text": t.text.to_qml(),
                "text2": t.text2.to_qml(),
                "text3": t.text3.to_qml(),
                "hairline": t.hairline.to_qml(),
                "highlight": t.highlight.to_qml(),
                "accent": t.accent.to_qml(),
                "accent2": t.accent2.to_qml(),
                "secondAccent": p.second_accent().to_qml(),
                "green": t.green.to_qml(),
                "orange": t.orange.to_qml(),
                "red": t.red.to_qml(),
                "yellow": t.yellow.to_qml(),
                "onAccent": t.on_accent.to_qml(),
                "accentSoft": t.accent_soft.to_qml(),
                "redSoft": t.red_soft.to_qml(),
                "orangeSoft": t.orange_soft.to_qml(),
                "greenSoft": t.green_soft.to_qml(),
                "glassBase": t.glass_base.to_qml(),
                "glassSide": t.glass_side.to_qml(),
                "glassCard": t.glass_card.to_qml(),
                "glassEdge": t.glass_edge.to_qml(),
                "glassField": t.glass_field.to_qml(),
                "accentEdge": t.accent_edge.to_qml(),
                "useGradient": t.use_gradient,
                "fillStart": fill0.to_qml(),
                "fillEnd": fill1.to_qml(),
                "outlineStart": out0.to_qml(),
                "outlineEnd": out1.to_qml(),
                "outlineMode": self.store.s.outline,
                "outlineWidth": self.store.s.outline_width,
                "fontFamily": self.ui_font_family(),
                "monoFontFamily": "JetBrainsMono Nerd Font",
                "iconFontFamily": "Segoe Fluent Icons",
                "animScale": self.store.s.anim_scale(),
                "springy": self.store.s.springy,
                "contentMotion": self.store.s.content_motion,
                "shadows": self.store.s.shadows,
                "extraMotion": self.store.s.extra_motion,
                "ambientMedia": self.store.s.ambient_media,
                "palettes": cards,
                "rainbow": rainbow_hex,
            }),
        );
    }

    pub fn push_settings(&self) {
        let s = &self.store.s;
        let hk_rows: Vec<Value> = DEFAULT_HOTKEYS
            .iter()
            .map(|&(id, def_combo, label)| {
                let cur = s.hotkeys.get(id).cloned().unwrap_or_default();
                json!({
                    "id": id,
                    "label": label,
                    "combo": cur,
                    "defaultCombo": def_combo,
                    "conflict": self.hotkeys.failed.contains(id),
                })
            })
            .collect();

        let all_ordered = self.ordered_pages(true);
        let page_rows: Vec<Value> = all_ordered
            .iter()
            .map(|k| {
                let (lbl, glyph, note) = match k.as_str() {
                    "home" => ("Home", "\u{E80F}", "Always on"),
                    "media" => ("Media", "\u{E8D6}", "Only while something is playing"),
                    "ai" => ("AI chat", "\u{E8BD}", ""),
                    "timer" => ("Timer", "\u{E916}", ""),
                    "todo" => ("To-do", "\u{E9D5}", ""),
                    "shelf" => ("Shelf", "\u{E8B7}", ""),
                    "system" => ("System", "\u{E9D9}", ""),
                    "games" => ("Games", "\u{E7FC}", ""),
                    _ => ("Home", "\u{E80F}", ""),
                };
                json!({
                    "key": k,
                    "label": lbl,
                    "glyph": glyph,
                    "note": note,
                    "visible": k == "home" || !s.hidden_pages.contains(k),
                    "canHide": k != "home",
                })
            })
            .collect();

        let active_tiles = self.active_home_shortcuts();
        let tile_catalog: Vec<Value> = HOME_SHORTCUT_CATALOG
            .iter()
            .map(|&(id, glyph, label)| {
                let order = active_tiles
                    .iter()
                    .position(|x| x == id)
                    .map(|i| (i + 1) as i32)
                    .unwrap_or(0);
                json!({
                    "id": id,
                    "glyph": glyph,
                    "label": label,
                    "selected": order > 0,
                    "order": order,
                })
            })
            .collect();

        let recent_apps = self
            .notify_svc
            .as_ref()
            .map(|n| n.recent_apps())
            .unwrap_or_default();
        let recent_chips: Vec<Value> = recent_apps
            .into_iter()
            .map(|app| {
                let low = app.to_ascii_lowercase();
                let muted = s
                    .notify_muted
                    .iter()
                    .any(|m| !m.trim().is_empty() && low.contains(&m.trim().to_ascii_lowercase()));
                json!({ "name": app, "muted": muted })
            })
            .collect();

        let mut raw = serde_json::to_value(s).unwrap_or_else(|_| json!({}));
        if let Some(obj) = raw.as_object_mut() {
            obj.insert("startup".into(), json!(is_startup()));
            obj.insert("hotkeyRows".into(), json!(hk_rows));
            obj.insert("pageRows".into(), json!(page_rows));
            obj.insert("homeCatalog".into(), json!(tile_catalog));
            obj.insert("recentNotifyApps".into(), json!(recent_chips));
            obj.insert("notifyStatus".into(), json!(self.notify_status));
            obj.insert("notifyMutedCsv".into(), json!(s.notify_muted.join(", ")));
            obj.insert(
                "audioAvailable".into(),
                json!(self.audio.as_ref().map(|a| a.available).unwrap_or(false)),
            );
            obj.insert(
                "brightnessAvailable".into(),
                json!(self
                    .brightness
                    .as_ref()
                    .map(|b| b.is_available())
                    .unwrap_or(false)),
            );
            obj.insert(
                "mediaAvailable".into(),
                json!(self
                    .media_svc
                    .as_ref()
                    .map(|m| m.is_available())
                    .unwrap_or(false)),
            );
            obj.insert(
                "btAvailable".into(),
                json!(self.bt_svc.as_ref().map(|b| b.available).unwrap_or(false)),
            );
            obj.insert("appsIndexedCount".into(), json!(self.apps.apps.len()));
            obj.insert("dataDir".into(), json!(data_dir().to_string_lossy()));
            obj.insert("version".into(), json!(VERSION));
            obj.insert("repo".into(), json!(REPO));
            obj.insert("defaultPrompt".into(), json!(DEFAULT_PROMPT));
            obj.insert(
                "hasWallhavenKey".into(),
                json!(!crate::store::unprotect(&s.wallhaven_key_enc).is_empty()),
            );
            obj.insert("wallhavenPurityBitsResolved".into(), json!(purity_bits(s)));
            // Settings → Home → Weather: what the city resolved to, or why it didn't
            let weather_status = if s.weather_city.trim().is_empty() {
                "Off: type a city to show the weather on Home.".to_string()
            } else if let Some(w) = &self.weather {
                let (label, _) = crate::weather::describe(w.code, w.is_day);
                format!("{} · {} {}", w.place, crate::weather::deg(w.temp), label.to_lowercase())
            } else if !self.weather_error.is_empty() {
                format!("Couldn't load: {}", self.weather_error)
            } else {
                "Looking it up…".to_string()
            };
            obj.insert("weatherStatus".into(), json!(weather_status));
            obj.insert("weatherOk".into(), json!(self.weather.is_some()));
        }
        qt::set_slice(SliceId::Settings, &raw);
    }

    pub fn push_island(&self) {
        let now = Instant::now();
        let s = &self.store.s;
        let (ph, idle_w, act_w, peek_w, peek_h) = self.size_metrics();
        let mini = self.want_mini() && !self.mini_reveal;
        let music_on = self.music_active_on_pill(now);

        let dt = Local::now();
        let time_str = if !s.idle_clock {
            String::new()
        } else if s.clock_24h {
            if s.clock_seconds {
                dt.format("%H:%M:%S").to_string()
            } else {
                dt.format("%H:%M").to_string()
            }
        } else if s.clock_seconds {
            dt.format("%-I:%M:%S %p").to_string()
        } else {
            dt.format("%-I:%M %p").to_string()
        };
        let date_prefix = if s.idle_date {
            dt.format("%a %-d %b").to_string()
        } else {
            String::new()
        };
        let pill_clock = match (!date_prefix.is_empty(), !time_str.is_empty()) {
            (true, true) => format!("{}  ·  {}", date_prefix, time_str),
            (true, false) => date_prefix.clone(),
            (false, true) => time_str.clone(),
            (false, false) => String::new(),
        };

        let closed_mode = if mini {
            "mini"
        } else if self.active_toast.is_some() {
            "event"
        } else if music_on {
            // music keeps the pill even while a timer runs: the timer moves to a bubble on the left
            "media"
        } else if self.timer.running {
            "timer"
        } else if !s.show_when_idle {
            "empty"
        } else {
            "idle"
        };

        // While an activity (music, a timer) has the pill, the clock and date don't vanish: they move
        // to a small round bubble on its right (hours over minutes; hovered, it shows the date).
        // Parts sent separately so the bubble can stack them. No seconds, no AM/PM.
        let clock_bubble = s.clock_bubble
            && matches!(closed_mode, "media" | "timer")
            && (s.idle_clock || s.idle_date)
            && !self.expanded
            && self.overlay.is_empty();
        // A timer running under music: its own bubble, on the pill's left
        let timer_bubble = self.timer.running
            && closed_mode == "media"
            && !self.expanded
            && self.overlay.is_empty();
        let (bubble_hour, bubble_minute) = if s.idle_clock {
            (
                dt.format(if s.clock_24h { "%H" } else { "%-I" }).to_string(),
                dt.format("%M").to_string(),
            )
        } else {
            (String::new(), String::new())
        };
        let (bubble_weekday, bubble_day) = if s.idle_date {
            (dt.format("%a").to_string(), dt.format("%-d %b").to_string())
        } else {
            (String::new(), String::new())
        };

        let hidden_fullscreen =
            self.fullscreen && !s.fullscreen_notch && !self.expanded && self.overlay.is_empty();

        // Synced lyrics on the music pill: it widens once per song to fit its usual line (not per
        // line: a pill that changed width every few seconds would never sit still), between the
        // artwork (ph + 5 from the left) and the bars (48 from the right). Capped so the bubbles
        // still fit in the island window at large scales.
        let lyric_mode = closed_mode == "media" && self.lyrics_on_pill(now);
        let lyric_w = {
            let scale = s.scale.clamp(0.6, 1.6);
            let max_w = (800.0 / scale - 2.0 * (ph + 16.0)).min(460.0).max(act_w);
            (self.lyrics_text_w + ph + 59.0).ceil().clamp(act_w, max_w)
        };
        let (lyric_text, lyric_dur) = match (&self.lyrics, self.pill_lyric) {
            (Some(crate::lyrics::Lyrics::Synced(lines)), Some(i)) if lyric_mode => {
                match lines.get(i) {
                    Some(l) => (
                        l.text.clone(),
                        lines.get(i + 1).map_or(4.0, |n| (n.t - l.t).clamp(0.5, 30.0)),
                    ),
                    None => (String::new(), 0.0),
                }
            }
            _ => (String::new(), 0.0),
        };

        let (closed_w, closed_h) = match closed_mode {
            "mini" => {
                if self.mini_peek {
                    (118.0, 11.0)
                } else {
                    (84.0, 8.0)
                }
            }
            "event" => {
                if let Some(ev) = &self.active_toast {
                    match ev.kind.as_str() {
                        "osd" | "charging" => (peek_w, peek_h),
                        "track" => ((peek_w + 46.0).min(430.0), peek_h + 14.0),
                        "notify" => (
                            420.0,
                            if ev.body.chars().count() > 46 {
                                92.0
                            } else {
                                78.0
                            },
                        ),
                        "welcome" => {
                            // Fit the card to its text instead of a fixed 410 that left a wide
                            // empty tail. Chrome: 15 margin + 44 icon + 13 gap + 18 margin + slack.
                            // Per-char widths lean generous (16 px DemiBold title, 12 px subtitle)
                            // so a real name never gets elided by a short estimate.
                            let title_w = ev.title.chars().count() as f64 * 8.8;
                            let sub_w = ev.subtitle.chars().count() as f64 * 6.6;
                            let w = (title_w.max(sub_w) + 100.0).ceil().clamp(250.0, 410.0);
                            (w, 76.0)
                        }
                        "drop" => (380.0, 116.0),
                        _ => {
                            // Title is 14 px DemiBold, subtitle 12 px regular: measure each line at
                            // its own size (one 7.4 px/char for both over-sized long subtitles).
                            // Chrome: 11 margin + 34 icon + 11 gap + 18 margin + slack.
                            let title_w = ev.title.chars().count() as f64 * 7.8;
                            let sub_w = ev.subtitle.chars().count() as f64 * 6.6;
                            let est = (title_w.max(sub_w) + 84.0)
                                .ceil()
                                .clamp(peek_w - 30.0, 450.0);
                            (est, peek_h + 12.0)
                        }
                    }
                } else {
                    (idle_w, ph)
                }
            }
            "media" => (if lyric_mode { lyric_w } else { act_w }, ph),
            "timer" => ((act_w * 0.78).round(), ph),
            "empty" => (60.0, 6.0),
            _ => {
                let shelf_extra = if s.shelf_items.is_empty() { 0.0 } else { 42.0 };
                let text_w = (pill_clock.chars().count() as f64) * 7.2 + 40.0 + shelf_extra;
                (idle_w.max(text_w.ceil()), ph)
            }
        };

        // Privacy dots (camera green, microphone orange) at the pill's right end. The pill grows by
        // their width so nothing it shows has to move under them; the mini tab shows them beside
        // its handle, and an "empty" island wakes up as a small pill to show them.
        let (cam_on, mic_on) = match (&self.privacy, s.privacy_dots) {
            (Some(p), true) => (!p.camera.is_empty(), !p.mic.is_empty()),
            _ => (false, false),
        };
        let dots = cam_on as i32 + mic_on as i32;
        let privacy_inset = if dots > 0 && matches!(closed_mode, "idle" | "media" | "timer") {
            6.0 + 9.0 * dots as f64
        } else {
            0.0
        };
        // nothing else on the island ("show when idle" off): a small pill holding only the dots
        let dots_only = closed_mode == "empty" && dots > 0;
        let closed_mode = if dots_only { "idle" } else { closed_mode };
        let (closed_w, closed_h) = if dots_only {
            (30.0 + 9.0 * dots as f64, ph)
        } else {
            (closed_w + privacy_inset, closed_h)
        };

        let exp_base_w = if s.expanded_width == 420 {
            444.0
        } else {
            (s.expanded_width as f64).clamp(380.0, 580.0)
        };
        let (target_w, target_h) = if self.overlay == "launcher" {
            let h = if self.launcher_query.trim().is_empty() {
                452.0
            } else {
                let rows_h: f64 = self
                    .launcher_results
                    .iter()
                    .map(|r| if r.kind == "calc" { 54.0 } else { 46.0 })
                    .sum();
                (16.0 + 48.0 + 10.0 + rows_h + 16.0).clamp(146.0, 452.0)
            };
            (568.0, h)
        } else if self.overlay == "wallpaper" {
            (668.0, 480.0)
        } else if self.expanded {
            let pw = if self.current_page == "ai" && self.ai_big {
                628.0
            } else if self.current_page == "games" {
                exp_base_w.max(444.0)
            } else {
                exp_base_w
            };
            let page_h = match self.current_page.as_str() {
                "home" => 222.0,
                "media" => 212.0,
                "ai" => {
                    if self.ai_big {
                        530.0
                    } else {
                        382.0
                    }
                }
                "timer" => 228.0,
                "todo" => 270.0,
                "shelf" => 218.0,
                "system" => 252.0,
                "games" => self.games.height().max(216.0),
                _ => 222.0,
            };
            (pw, page_h + 40.0)
        } else {
            (closed_w, closed_h)
        };

        let attached = s.style == 1 || closed_mode == "mini" || self.mini_reveal;
        let top_gap = if closed_mode == "mini" {
            0.0
        } else if attached {
            (s.offset_y as f64).max(0.0)
        } else {
            6.0 + (s.offset_y as f64).max(0.0)
        };

        let corner_r = if closed_mode == "mini" {
            target_h * 0.5
        } else if !self.expanded && self.overlay.is_empty() && target_h <= ph + 30.0 {
            match s.shape {
                1 => (target_h * 0.5).min(12.0),
                2 => (target_h * 0.5).min(8.0),
                _ => target_h * 0.5,
            }
        } else {
            match s.shape {
                1 => 22.0,
                2 => 12.0,
                _ => 32.0,
            }
        };

        let ear_s = if closed_mode == "mini" {
            target_h.min(5.0)
        } else if attached {
            (target_h * 0.45).min(10.0)
        } else {
            0.0
        };

        let pages = self.ordered_pages(false);
        let page_items: Vec<Value> = pages
            .iter()
            .map(|k| {
                let (lbl, glyph) = match k.as_str() {
                    "home" => ("Home", "\u{E80F}"),
                    "media" => ("Media", "\u{E8D6}"),
                    "ai" => ("AI", "\u{E8BD}"),
                    "timer" => ("Timer", "\u{E916}"),
                    "todo" => ("To-do", "\u{E9D5}"),
                    "shelf" => ("Shelf", "\u{E8B7}"),
                    "system" => ("System", "\u{E9D9}"),
                    "games" => ("Games", "\u{E7FC}"),
                    _ => ("Home", "\u{E80F}"),
                };
                json!({ "key": k, "label": lbl, "glyph": glyph })
            })
            .collect();

        // Home greeting, clock & Now card
        let hr = dt.hour();
        let part = match hr {
            0..=4 => "night",
            5..=11 => "morning",
            12..=17 => "afternoon",
            _ => "evening",
        };
        let greet = if s.user_name.trim().is_empty() {
            format!("Good {}", part)
        } else {
            format!("Good {}, {}", part, s.user_name.trim())
        };
        let home_clock = if s.clock_24h {
            dt.format("%H:%M").to_string()
        } else {
            dt.format("%-I:%M").to_string()
        };
        let home_ampm = if s.clock_24h {
            String::new()
        } else {
            dt.format("%p").to_string()
        };
        let home_date = dt.format("%A, %B %-d").to_string();

        let open_todos: Vec<&crate::store::TodoItem> =
            self.store.todos.iter().filter(|t| !t.done).collect();

        let now_card = if self.timer.running {
            let prog = if self.timer.total_secs > 0.0 {
                (1.0 - self.timer.rem_secs / self.timer.total_secs).clamp(0.0, 1.0)
            } else {
                0.0
            };
            json!({
                "kind": "timer",
                "page": "timer",
                "glyph": match &self.timer.focus {
                    _ if self.timer.paused => "\u{E769}",
                    Some(f) if f.phase == FocusPhase::Focus => "focus",
                    Some(_) => "caffeine",
                    None => "\u{E916}",
                },
                "title": if self.timer.paused {
                    format!("{} · paused", fmt_seconds(self.timer.rem_secs.ceil()))
                } else {
                    format!("{} left", fmt_seconds(self.timer.rem_secs.ceil()))
                },
                "sub": match &self.timer.focus {
                    Some(f) if f.phase == FocusPhase::Focus => {
                        format!("Focus · round {} of {}", f.round, f.rounds)
                    }
                    Some(f) if f.phase == FocusPhase::Break => {
                        format!("Break · round {} of {} next", f.round + 1, f.rounds)
                    }
                    Some(_) => "Long break · session done".to_string(),
                    None => format!("Timer · {} total", fmt_seconds(self.timer.total_secs)),
                },
                "progress": prog,
                "showProgress": true,
                "artUrl": "",
                "barColor": if self.timer.focus.as_ref().is_some_and(|f| f.phase != FocusPhase::Focus) {
                    self.tokens().green.to_qml()
                } else {
                    self.tokens().orange.to_qml()
                },
                "quickAction": "timer:pauseToggle",
                "quickGlyph": if self.timer.paused { "play" } else { "pause" },
            })
        } else if self.media.has_session && self.media.has_media && !self.media.title.is_empty() {
            let pos = self.interpolated_media_pos(now);
            let prog = if self.media.duration_secs > 0.5 {
                (pos / self.media.duration_secs).clamp(0.0, 1.0)
            } else {
                0.0
            };
            json!({
                "kind": "media",
                "page": "media",
                "glyph": if self.media.playing { "\u{E768}" } else { "\u{E769}" },
                "title": self.media.title,
                "sub": format!(
                    "{}{}",
                    if self.media.playing { "Now playing" } else { "Paused" },
                    if self.media.artist.is_empty() { String::new() } else { format!(" · {}", self.media.artist) }
                ),
                "progress": prog,
                "showProgress": self.media.duration_secs > 0.5,
                "artUrl": if self.media.art.is_some() { format!("image://di/media_art?v={}", self.media_art_rev) } else { String::new() },
                "barColor": self.media.art_color.to_qml(),
                "quickAction": "media:playPause",
                "quickGlyph": if self.media.playing { "pause" } else { "play" },
            })
        } else {
            let n = open_todos.len();
            let (title, sub) = if let Some(first) = open_todos.first() {
                (
                    first.text.clone(),
                    if n > 1 {
                        format!("{} more to-do{}", n - 1, if n == 2 { "" } else { "s" })
                    } else {
                        "Last one on the list".to_string()
                    },
                )
            } else {
                (
                    "You're all caught up".to_string(),
                    "No to-dos · click to add one".to_string(),
                )
            };
            json!({
                "kind": "todo",
                "page": "todo",
                "glyph": "\u{E73E}",
                "title": title,
                "sub": sub,
                "progress": 0.0,
                "showProgress": false,
                "artUrl": "",
                "barColor": self.tokens().accent.to_qml(),
                "quickAction": "",
                "quickGlyph": "chevron-right",
            })
        };

        let home_tiles: Vec<Value> = self
            .active_home_shortcuts()
            .into_iter()
            .map(|id| {
                let (_, glyph, label) = HOME_SHORTCUT_CATALOG
                    .iter()
                    .find(|&&(k, _, _)| k == id)
                    .copied()
                    .unwrap_or(("search", "\u{E721}", "Search"));
                let (badge, badge_kind, active) = match id.as_str() {
                    "caffeine" => (
                        if self.caffeine {
                            "On".to_string()
                        } else {
                            String::new()
                        },
                        "orange",
                        self.caffeine,
                    ),
                    "timer" if self.timer.running => (
                        if self.timer.paused {
                            "II".to_string()
                        } else {
                            fmt_seconds(self.timer.rem_secs.ceil())
                        },
                        "orange",
                        true,
                    ),
                    "todo" if !open_todos.is_empty() => {
                        (open_todos.len().to_string(), "green", false)
                    }
                    "shelf" if !s.shelf_items.is_empty() => {
                        (s.shelf_items.len().to_string(), "accent", false)
                    }
                    _ => (String::new(), "accent", false),
                };
                json!({
                    "id": id,
                    "glyph": glyph,
                    "label": label,
                    "badge": badge,
                    "badgeKind": badge_kind,
                    "active": active,
                })
            })
            .collect();

        let wants_focus = !self.overlay.is_empty()
            || (self.expanded
                && (self.pinned
                    || matches!(
                        self.current_page.as_str(),
                        "ai" | "todo" | "games"
                    )));

        let party_active = self
            .party_until
            .map(|u| now < u)
            .unwrap_or(false);

        qt::set_slice(
            SliceId::Island,
            &json!({
                "visible": !hidden_fullscreen && closed_mode != "empty",
                "closedMode": closed_mode,
                "expanded": self.expanded,
                "pinned": self.pinned,
                "overlay": self.overlay,
                "currentPage": self.current_page,
                "pages": page_items,
                "aiBig": self.ai_big,
                "style": s.style,
                "shape": s.shape,
                "scale": s.scale.clamp(0.6, 1.6),
                "offsetX": s.offset_x,
                "offsetY": s.offset_y,
                "topGap": top_gap,
                "pillH": ph,
                "targetW": target_w,
                "targetH": target_h,
                "cornerR": corner_r,
                "earS": ear_s,
                "attached": attached,
                "miniPeek": self.mini_peek,
                "pillClock": pill_clock,
                "clockBubble": clock_bubble,
                "timerBubble": timer_bubble,
                "bubbleHour": bubble_hour,
                "bubbleMinute": bubble_minute,
                "bubbleWeekday": bubble_weekday,
                "bubbleDay": bubble_day,
                "shelfCount": s.shelf_items.len(),
                "pillLyric": {
                    "on": lyric_mode,
                    // "" = between lines: the pill shows the title, dimmed
                    "text": lyric_text,
                    "title": self.media.title,
                    "seq": self.pill_lyric_seq,
                    // seconds until the next line (a long line's one glide must end before it)
                    "dur": lyric_dur,
                },
                "privacy": {
                    "cam": cam_on,
                    "mic": mic_on,
                    "inset": privacy_inset,
                    "dotsOnly": dots_only,
                },
                "caffeine": self.caffeine,
                "doNotDisturb": s.do_not_disturb,
                "partyActive": party_active,
                "partySeed": self.party_seed,
                "wantsFocus": wants_focus,
                "battery": {
                    "noBattery": self.battery.no_battery,
                    "percent": self.battery.percent,
                    "charging": self.battery.ac_online,
                },
                "home": {
                    "greeting": greet,
                    "clock": home_clock,
                    "ampm": home_ampm,
                    "date": home_date,
                    "nowCard": now_card,
                    "tiles": home_tiles,
                    "weather": self.weather_json(),
                }
            }),
        );
    }

    pub fn push_active_event(&self) {
        if let Some(ev) = &self.active_toast {
            let now = Instant::now();
            let frac_left = if ev.duration_ms == 0 {
                1.0
            } else if self.hovered && self.store.s.pause_on_hover {
                (ev.remain_ms as f64 / ev.duration_ms as f64).clamp(0.0, 1.0)
            } else {
                let el = now.saturating_duration_since(ev.started_at).as_millis() as u64;
                let rem = ev.remain_ms.saturating_sub(el);
                (rem as f64 / ev.duration_ms as f64).clamp(0.0, 1.0)
            };
            qt::set_slice(
                SliceId::ActiveEvent,
                &json!({
                    "active": true,
                    "key": ev.key,
                    "kind": ev.kind,
                    "priority": ev.priority,
                    "glyph": ev.glyph,
                    "accent": ev.accent,
                    "title": ev.title,
                    "subtitle": ev.subtitle,
                    "body": ev.body,
                    "appName": ev.app_name,
                    "value": ev.value,
                    "valueText": ev.value_text,
                    "interactiveSlider": ev.interactive_slider,
                    "iconUrl": ev.icon_url,
                    "count": ev.count,
                    "durationMs": ev.duration_ms,
                    "fracLeft": frac_left,
                }),
            );
        } else {
            qt::set_slice(SliceId::ActiveEvent, &json!({ "active": false }));
        }
    }

    pub fn interpolated_media_pos(&self, now: Instant) -> f64 {
        if !self.media.playing {
            return self.media.position_secs.max(0.0);
        }
        let el = now
            .saturating_duration_since(self.media.timeline_at)
            .as_secs_f64();
        let pos = self.media.position_secs + el;
        if self.media.duration_secs > 0.0 {
            pos.min(self.media.duration_secs).max(0.0)
        } else {
            pos.max(0.0)
        }
    }

    pub fn push_media(&self) {
        let now = Instant::now();
        let pos = self.interpolated_media_pos(now);
        let dur = self.media.duration_secs.max(0.0);
        let frac = if dur > 0.5 {
            (pos / dur).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // No reported length, but we timed this track from its start: show the running time.
        let estimated = dur <= 0.5 && self.media.position_estimated;
        let elapsed_txt = if dur > 0.5 || estimated {
            fmt_seconds(pos)
        } else {
            "--:--".to_string()
        };
        let remain_txt = if dur > 0.5 {
            format!("-{}", fmt_seconds((dur - pos).max(0.0)))
        } else {
            "--:--".to_string()
        };

        qt::set_slice(
            SliceId::Media,
            &json!({
                "hasSession": self.media.has_session,
                "sessionCount": self.media.session_count,
                "hasMedia": self.media.has_media,
                "playing": self.media.playing,
                "title": if self.media.title.is_empty() { "Untitled".to_string() } else { self.media.title.clone() },
                "artist": self.media.artist,
                "sourceName": if self.media.source_name.is_empty() { "Media".to_string() } else { self.media.source_name.clone() },
                "artUrl": if self.media.art.is_some() { format!("image://di/media_art?v={}", self.media_art_rev) } else { String::new() },
                "ambientUrl": if self.media.ambient_art.is_some() { format!("image://di/media_ambient?v={}", self.media_art_rev) } else { String::new() },
                "artColor": self.media.art_color.to_qml(),
                "durationSecs": dur,
                "positionSecs": pos,
                "progress": frac,
                "elapsedText": elapsed_txt,
                "remainText": remain_txt,
                "timelineKnown": dur > 0.5,
                "volume": self.audio.as_ref().map(|a| a.level as f64).unwrap_or(0.5),
                "muted": self.audio.as_ref().map(|a| a.muted).unwrap_or(false),
                "volumeAvailable": self.audio.as_ref().map(|a| a.available).unwrap_or(false),
                "timelineEstimated": estimated,
                "waveformMode": self.store.s.waveform,
            }),
        );
    }

    pub fn push_timer(&self) {
        let presets: Vec<Value> = self
            .store
            .s
            .timer_presets
            .split(',')
            .filter_map(|p| p.trim().parse::<i32>().ok())
            .filter(|&m| (1..=600).contains(&m))
            .take(6)
            .map(|m| {
                let lbl = if m % 60 == 0 && m >= 60 {
                    format!("{} h", m / 60)
                } else {
                    format!("{} min", m)
                };
                json!({ "mins": m, "label": lbl })
            })
            .collect();

        let setup_secs = (self.timer.setup_mins as f64) * 60.0;
        let setup_ends = (Local::now() + chrono::Duration::minutes(self.timer.setup_mins as i64))
            .format("Ends at %H:%M")
            .to_string();

        let run_ends = if self.timer.paused {
            "Tap resume to continue".to_string()
        } else {
            self.timer.ends_at().format("Ends at %H:%M").to_string()
        };
        let prog = if self.timer.total_secs > 0.0 {
            (1.0 - self.timer.rem_secs / self.timer.total_secs).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // just the time, for the timer bubble's hover capsule ("Ends" / "18:45")
        let ends_clock = if self.timer.running && !self.timer.paused {
            self.timer.ends_at().format("%H:%M").to_string()
        } else {
            String::new()
        };

        // Focus mode: the session as a list of phases (the setup preview strip, and the running
        // view's round dots), its length and when it would end if started now.
        let s = &self.store.s;
        let rounds = s.focus_rounds.clamp(1, 12);
        let mut plan: Vec<Value> = Vec::new();
        for r in 1..=rounds {
            plan.push(json!({ "phase": "focus", "mins": s.focus_mins, "round": r }));
            if r < rounds {
                plan.push(json!({ "phase": "break", "mins": s.break_mins, "round": r }));
            } else if s.long_break_mins > 0 {
                plan.push(json!({ "phase": "long", "mins": s.long_break_mins, "round": r }));
            }
        }
        let plan_mins: i32 = plan
            .iter()
            .map(|p| p["mins"].as_i64().unwrap_or(0) as i32)
            .sum();
        let focus_setup_ends = (Local::now() + chrono::Duration::minutes(plan_mins as i64))
            .format("Ends at %H:%M")
            .to_string();
        let (phase, round, session_rounds, phase_label) = match &self.timer.focus {
            Some(f) => (f.phase.key(), f.round, f.rounds, f.phase.label()),
            None => ("", 0, 0, ""),
        };
        // index of the running phase in `plan` (focus r → 2(r-1), its break → 2(r-1)+1)
        let plan_index = match &self.timer.focus {
            Some(f) => (f.round - 1) * 2 + if f.phase == FocusPhase::Focus { 0 } else { 1 },
            None => -1,
        };

        qt::set_slice(
            SliceId::Timer,
            &json!({
                "focusMode": s.timer_focus_mode,
                "focusMins": s.focus_mins,
                "breakMins": s.break_mins,
                "longBreakMins": s.long_break_mins,
                "focusRounds": rounds,
                "focusAutoNext": s.focus_auto_next,
                "focusPlan": plan,
                "focusPlanText": fmt_minutes(plan_mins),
                "focusSetupEnds": focus_setup_ends,
                "inSession": self.timer.focus.is_some(),
                "phase": phase,
                "phaseLabel": phase_label,
                "round": round,
                "rounds": session_rounds,
                "planIndex": plan_index,
                "running": self.timer.running,
                "paused": self.timer.paused,
                "endsClock": ends_clock,
                "setupMins": self.timer.setup_mins,
                "setupText": fmt_seconds(setup_secs),
                "setupEnds": setup_ends,
                "totalSecs": self.timer.total_secs,
                "totalText": fmt_seconds(self.timer.total_secs),
                "remSecs": self.timer.rem_secs,
                "remText": fmt_seconds(self.timer.rem_secs.ceil()),
                "runEnds": run_ends,
                "progress": prog,
                "presets": presets,
            }),
        );
    }

    pub fn push_todos(&self) {
        let total = self.store.todos.len();
        let done = self.store.todos.iter().filter(|t| t.done).count();
        let count_lbl = if total == 0 {
            String::new()
        } else if done == total {
            format!("All {} done", total)
        } else {
            format!("{} of {} done", done, total)
        };
        let prog = if total > 0 {
            done as f64 / total as f64
        } else {
            0.0
        };
        // `key` is stable across edits / reorders so QML can diff rows (and animate them) instead
        // of rebuilding the whole list on every change.
        let mut seen_keys = std::collections::HashSet::new();
        let rows: Vec<Value> = self
            .store
            .todos
            .iter()
            .enumerate()
            .map(|(idx, it)| {
                let mut key = format!("t{}", it.created);
                let mut n = 1;
                while !seen_keys.insert(key.clone()) {
                    n += 1;
                    key = format!("t{}-{}", it.created, n);
                }
                json!({
                    "key": key,
                    "idx": idx,
                    "text": it.text,
                    "done": it.done,
                    "age": it.age_label(),
                })
            })
            .collect();

        qt::set_slice(
            SliceId::Todos,
            &json!({
                "items": rows,
                "total": total,
                "done": done,
                "max": self.store.s.todo_max,
                "countLabel": count_lbl,
                "progress": prog,
            }),
        );
    }

    pub fn push_shelf(&mut self) {
        self.store.s.shelf_items.retain(|p| {
            let pt = Path::new(p);
            pt.is_file() || pt.is_dir()
        });
        let mut total_bytes = 0u64;
        let mut folders = 0usize;
        let mut items = Vec::new();

        for (idx, path_str) in self.store.s.shelf_items.iter().enumerate() {
            let p = Path::new(path_str);
            let is_dir = p.is_dir();
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(path_str)
                .to_string();
            let ext = if is_dir {
                String::new()
            } else {
                p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_uppercase())
                    .unwrap_or_default()
            };
            let size_lbl = if is_dir {
                folders += 1;
                "Folder".to_string()
            } else {
                let sz = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                total_bytes += sz;
                fmt_bytes(sz as f64)
            };

            let img_key = format!("shelf/{}", idx);
            if let Some(img) = shell_thumb(path_str, 96).or_else(|| file_icon(p)) {
                qt::set_image(img_key.clone(), Arc::new(img));
            }
            let has_img = qt::has_image(&img_key);
            items.push(json!({
                "idx": idx,
                "path": path_str,
                "name": middle_trim(&name, 13),
                "fullName": name,
                "ext": ext,
                "isDir": is_dir,
                "sizeText": size_lbl,
                "iconUrl": if has_img { format!("image://di/{}?n={}", img_key, self.store.s.shelf_items.len()) } else { String::new() },
            }));
        }

        let n = items.len();
        let header = if n == 0 {
            "Shelf".to_string()
        } else {
            format!("Shelf · {} item{}", n, if n == 1 { "" } else { "s" })
        };
        let sub = if n == 0 {
            "Empty".to_string()
        } else if folders > 0 && total_bytes > 0 {
            format!(
                "{} · {} folder{}",
                fmt_bytes(total_bytes as f64),
                folders,
                if folders == 1 { "" } else { "s" }
            )
        } else if folders > 0 {
            format!("{} folder{}", folders, if folders == 1 { "" } else { "s" })
        } else {
            fmt_bytes(total_bytes as f64)
        };

        self.shelf_files = json!({
            "items": items,
            "count": n,
            "header": header,
            "sub": sub,
        });
        self.publish_shelf();
    }

    /// Sends the Shelf slice: the cached file part plus the clipboard history. Cheap (no file
    /// thumbnails), so every copy can call it.
    pub fn publish_shelf(&mut self) {
        let now_l = Local::now();
        let on = self.store.s.clip_history;
        let clips: Vec<Value> = if on {
            self.clips
                .iter()
                .map(|e| {
                    let lines = e.line_count();
                    json!({
                        "key": format!("c{}", e.id),
                        "id": e.id,
                        // a hidden secret's text never leaves Rust: dots until revealed
                        "text": e.preview(220, 7),
                        "secret": e.secret,
                        "revealed": e.revealed,
                        "info": if lines > 1 && (!e.secret || e.revealed) {
                            format!("{} lines", lines)
                        } else if e.secret {
                            "Password".to_string()
                        } else {
                            String::new()
                        },
                        "ago": e.ago(now_l),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        let mut v = self.shelf_files.clone();
        if let Some(o) = v.as_object_mut() {
            o.insert("dragMode".into(), json!(self.store.s.shelf_drag_mode));
            o.insert("keepAfterDrag".into(), json!(self.store.s.shelf_keep_after_drag));
            o.insert("max".into(), json!(self.store.s.shelf_max));
            o.insert("clipOn".into(), json!(on));
            o.insert("clipCount".into(), json!(clips.len()));
            o.insert("clips".into(), json!(clips));
        }
        qt::set_slice(SliceId::Shelf, &v);
    }

    /// Cheap counters on this thread; the slow WMI temperature query runs on a worker and
    /// arrives later as `AppEvent::CpuTempRead`, so the System page opens without a stall.
    fn refresh_stats(&mut self) {
        self.sys_stats.sample_sync();
        if self.sys_stats.begin_temp_read() {
            let sink = self.sink.clone();
            std::thread::spawn(move || {
                let t = crate::services::power_sys::read_cpu_temp_blocking();
                sink.send(AppEvent::CpuTempRead(t));
            });
        }
        self.push_stats();
    }

    pub fn push_stats(&self) {
        let t = self.tokens();
        let st = &self.sys_stats.latest;
        let load_col = |f: f64| -> String {
            if f >= 0.90 {
                t.red.to_qml()
            } else if f >= 0.70 {
                t.orange.to_qml()
            } else {
                t.accent.to_qml()
            }
        };

        let cpu_f = st.cpu.clamp(0.0, 1.0);
        let mem_f = if st.mem_total > 0 {
            (st.mem_used as f64 / st.mem_total as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let disk_f = if st.disk_total > 0 {
            (st.disk_used as f64 / st.disk_total as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let disk_free = st.disk_total.saturating_sub(st.disk_used);

        let cpu_sub = if let Some(tc) = st.temp_c {
            format!("{:.0}°C", tc)
        } else if cpu_f >= 0.70 {
            "Busy".to_string()
        } else {
            "Normal".to_string()
        };

        let up_mins = st.uptime_ms / 60_000;
        let up_days = up_mins / 1440;
        let up_hrs = (up_mins % 1440) / 60;
        let up_rem_m = up_mins % 60;
        let up_txt = if up_days > 0 {
            format!("Up {}d {}h {}m", up_days, up_hrs, up_rem_m)
        } else {
            format!("Up {}h {}m", up_hrs, up_rem_m)
        };

        let hist: Vec<f64> = self.sys_stats.history.iter().copied().collect();

        qt::set_slice(
            SliceId::Stats,
            &json!({
                "cpu": cpu_f,
                "cpuPct": (cpu_f * 100.0).round() as i32,
                "cpuColor": load_col(cpu_f),
                "cpuSub": cpu_sub,
                "mem": mem_f,
                "memPct": (mem_f * 100.0).round() as i32,
                "memColor": load_col(mem_f),
                "memSub": format!("{} / {}", fmt_bytes(st.mem_used as f64), fmt_bytes(st.mem_total as f64)),
                "disk": disk_f,
                "diskPct": (disk_f * 100.0).round() as i32,
                "diskColor": load_col(disk_f),
                "diskSub": format!("{} free", fmt_bytes(disk_free as f64)),
                "uptime": up_txt,
                "processes": format!("{} processes", st.proc_count),
                "virtualMem": format!("Virtual {} / {}", fmt_bytes(st.commit_used as f64), fmt_bytes(st.commit_total as f64)),
                "history": hist,
            }),
        );
    }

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

    pub fn push_games(&self) {
        let now = Instant::now();
        let t = self.tokens();
        let js = self.games.to_json(&self.store.s, &t, now);
        qt::set_slice(SliceId::Games, &js);
    }

    pub fn push_launcher(&mut self) {
        let q = self.launcher_query.trim().to_string();
        if q.is_empty() {
            self.launcher_results.clear();
            self.launcher_sel = 0;
        } else {
            self.launcher_results = self.apps.search(&q, &self.store.s);
            if self.launcher_sel >= self.launcher_results.len() {
                self.launcher_sel = 0;
            }
        }

        let results_json: Vec<Value> = self
            .launcher_results
            .iter()
            .enumerate()
            .map(|(idx, r)| {
                let mut icon_url = String::new();
                if r.kind == "app" {
                    if let Some(app_pos) = self.apps.apps.iter().position(|a| a.path == r.key) {
                        let k = format!("app/{}", app_pos);
                        if qt::has_image(&k) {
                            icon_url = format!("image://di/{}", k);
                        }
                    }
                }
                let action_lbl = match r.kind {
                    "calc" => "Copy",
                    "web" => "Search",
                    "cmd" => "Run",
                    "action" => "Go",
                    _ => "Open",
                };
                json!({
                    "idx": idx,
                    "kind": r.kind,
                    "title": r.title,
                    "sub": r.sub,
                    "glyph": r.glyph,
                    "iconUrl": icon_url,
                    "actionLabel": action_lbl,
                })
            })
            .collect();

        let freq_json: Vec<Value> = if q.is_empty() {
            self.apps
                .frequent(&self.store.s, 8)
                .into_iter()
                .map(|r| {
                    let mut icon_url = String::new();
                    if let Some(pos) = self.apps.apps.iter().position(|a| a.path == r.key) {
                        let k = format!("app/{}", pos);
                        if qt::has_image(&k) {
                            icon_url = format!("image://di/{}", k);
                        }
                    }
                    json!({
                        "name": r.title,
                        "path": r.key,
                        "iconUrl": icon_url,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        let browse_json: Vec<Value> = if q.is_empty() {
            self.apps
                .apps
                .iter()
                .enumerate()
                .take(96)
                .map(|(idx, a)| {
                    let k = format!("app/{}", idx);
                    let icon_url = if qt::has_image(&k) {
                        format!("image://di/{}", k)
                    } else {
                        String::new()
                    };
                    json!({
                        "name": a.name,
                        "path": a.path,
                        "iconUrl": icon_url,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        qt::set_slice(
            SliceId::Launcher,
            &json!({
                "query": self.launcher_query,
                "selected": self.launcher_sel,
                "results": results_json,
                "frequent": freq_json,
                "allApps": browse_json,
                "totalApps": self.apps.apps.len(),
            }),
        );
    }

    pub fn push_wallpapers(&self) {
        let s = &self.store.s;
        let fit_label = match s.wallpaper_fit {
            1 => "Fit",
            2 => "Center",
            3 => "Span",
            _ => "Fill",
        };
        let local_items: Vec<Value> = self
            .wall
            .local_files
            .iter()
            .enumerate()
            .map(|(idx, p)| {
                let k = format!("wall_local/{}/{}", self.wall.local_gen, idx);
                let url = if qt::has_image(&k) {
                    format!("image://di/{}", k)
                } else {
                    String::new()
                };
                let is_cur = p.eq_ignore_ascii_case(&self.wall.current_path);
                let name = Path::new(p)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                json!({
                    "idx": idx,
                    "path": p,
                    "name": name,
                    "thumbUrl": url,
                    "isCurrent": is_cur,
                })
            })
            .collect();

        let online_items: Vec<Value> = self
            .wall
            .online_items
            .iter()
            .enumerate()
            .map(|(idx, w)| {
                let k = format!("wall_online/{}/{}", w.provider, w.id);
                let kb = format!("wall_online_blur/{}/{}", w.provider, w.id);
                let url = if qt::has_image(&k) {
                    format!("image://di/{}", k)
                } else {
                    String::new()
                };
                let blur_url = if qt::has_image(&kb) {
                    format!("image://di/{}", kb)
                } else {
                    url.clone()
                };
                let dl_key = format!("{}:{}", w.provider, w.id);
                let prog = self.wall.download_prog.get(&dl_key).copied().unwrap_or(-1.0);
                json!({
                    "idx": idx,
                    "id": w.id,
                    "provider": w.provider,
                    "title": w.title,
                    "res": w.res,
                    "nsfw": w.nsfw,
                    "thumbUrl": url,
                    "blurUrl": blur_url,
                    "pageUrl": w.page,
                    "downloading": prog >= 0.0,
                    "progress": prog.max(0.0),
                })
            })
            .collect();

        let provs: Vec<Value> = ONLINE_PROVIDERS
            .iter()
            .map(|&p| json!({ "id": p, "label": online_label(p) }))
            .collect();
        let sorts: Vec<&str> = online_sorts(&s.online_provider).to_vec();
        let pbits = purity_bits(s);
        let cats = if s.wallhaven_categories.len() == 3 {
            s.wallhaven_categories.clone()
        } else {
            "111".to_string()
        };

        qt::set_slice(
            SliceId::Wallpapers,
            &json!({
                "tab": self.wall.tab,
                "folder": s.wallpaper_dir,
                "currentPath": self.wall.current_path,
                "fit": s.wallpaper_fit,
                "fitLabel": fit_label,
                "localCount": local_items.len(),
                "localItems": local_items,
                "onlineProvider": s.online_provider,
                "onlineProviderLabel": online_label(&s.online_provider),
                "onlineProviders": provs,
                "onlineSort": s.online_sort,
                "onlineSorts": sorts,
                "searchable": online_searchable(&s.online_provider),
                "query": self.wall.online_query,
                "cats": cats,
                "purityBits": pbits,
                "blurNsfw": s.wallhaven_blur_nsfw,
                "hasWallhavenKey": !crate::store::unprotect(&s.wallhaven_key_enc).is_empty(),
                "loading": self.wall.online_loading,
                "hasMore": self.wall.online_has_more,
                "error": self.wall.online_error,
                "onlineItems": online_items,
            }),
        );
    }

    pub fn push_windows(&self) {
        let upd = self
            .updater
            .as_ref()
            .map(|u| u.snapshot())
            .unwrap_or_default();
        let state_str = match upd.state {
            UpdateState::Idle => "idle",
            UpdateState::Checking => "checking",
            UpdateState::UpToDate => "upToDate",
            UpdateState::Available => "available",
            UpdateState::Downloading => "downloading",
            UpdateState::Installing => "installing",
            UpdateState::Error => "error",
        };
        qt::set_slice(
            SliceId::Windows,
            &json!({
                "settingsOpen": self.settings_open,
                "settingsSection": self.settings_section,
                "wizardOpen": self.wizard_open,
                "wizardStep": self.wizard_step,
                "todoFloatFromIsland": self.todo_float_from_island,
                "todoFloatPing": self.todo_float_ping,
                "installed": installer::is_installed(),
                "runningInstalled": installer::running_installed(),
                "installDir": installer::install_dir().to_string_lossy(),
                "hasDesktopShortcut": installer::has_desktop_shortcut(),
                "startup": is_startup(),
                "firstRun": self.store.first_run,
                "updater": {
                    "state": state_str,
                    "latestVersion": upd.latest_version,
                    "pageUrl": upd.page_url,
                    "hasAsset": !upd.asset_url.is_empty(),
                    "error": upd.error,
                    "progress": (upd.progress * 100.0).round() as i32,
                }
            }),
        );
    }

    // ========================================================================
    // Toast Queue & Island Expand/Collapse
    // ========================================================================

    pub fn post_toast(&mut self, mut ev: ToastEvent) {
        let now = Instant::now();
        ev.started_at = now;
        ev.remain_ms = ev.duration_ms;

        // Quiet fullscreen handling
        if self.fullscreen
            && self.store.s.fullscreen_quiet
            && !self.expanded
            && ev.priority <= PRI_TRACK
        {
            let col = if ev.kind == "track" {
                self.media.art_color.to_qml()
            } else {
                ev.accent.clone()
            };
            qt::emit_mini_ping(&col);
            return;
        }

        if self.expanded || !self.overlay.is_empty() {
            if ev.priority >= PRI_URGENT {
                self.collapse();
            } else if ev.queueable {
                self.enqueue_toast(ev);
                return;
            } else {
                return;
            }
        }

        if let Some(cur) = &mut self.active_toast {
            if !ev.key.is_empty() && cur.key == ev.key {
                let prev_count = cur.count;
                *cur = ev;
                if cur.kind == "notify" {
                    cur.count = prev_count + 1;
                }
                self.push_active_event();
                self.push_island();
                return;
            }
            if ev.priority >= cur.priority {
                let old = self.active_toast.take().unwrap();
                if old.queueable {
                    self.enqueue_toast(old);
                }
                self.active_toast = Some(ev);
                self.push_active_event();
                self.push_island();
                return;
            }
            if ev.queueable {
                self.enqueue_toast(ev);
            }
            return;
        }

        self.active_toast = Some(ev);
        self.push_active_event();
        self.push_island();
    }

    fn enqueue_toast(&mut self, mut ev: ToastEvent) {
        if let Some(existing) = self
            .toast_queue
            .iter_mut()
            .find(|q| !ev.key.is_empty() && q.key == ev.key)
        {
            let cnt = existing.count;
            *existing = ev;
            if existing.kind == "notify" {
                existing.count = cnt + 1;
            }
            return;
        }
        if self.toast_queue.len() >= 12 {
            self.toast_queue.remove(0);
        }
        ev.count = ev.count.max(1);
        self.toast_queue.push(ev);
    }

    pub fn dismiss_toast(&mut self) {
        if let Some(old) = self.active_toast.take() {
            if matches!(old.click_action, ToastAction::StopAlarm) {
                stop_alarm_sound();
            }
        }
        self.pop_next_queued_toast();
        self.push_active_event();
        self.push_island();
    }

    fn pop_next_queued_toast(&mut self) {
        if self.active_toast.is_some() || self.expanded || !self.overlay.is_empty() {
            return;
        }
        if self.toast_queue.is_empty() {
            return;
        }
        let mut best_idx = 0usize;
        for i in 1..self.toast_queue.len() {
            if self.toast_queue[i].priority > self.toast_queue[best_idx].priority {
                best_idx = i;
            }
        }
        let mut next = self.toast_queue.remove(best_idx);
        next.started_at = Instant::now();
        next.remain_ms = next.duration_ms;
        self.active_toast = Some(next);
    }

    pub fn expand(&mut self, page: Option<&str>, pin: bool) {
        // The To-do list lives in its floating window right now: asking for it (hotkey, IPC,
        // a Home tile) brings that window forward instead of opening a page the island doesn't have.
        if page == Some("todo") && self.store.s.todo_float {
            self.todo_float_ping = self.todo_float_ping.wrapping_add(1);
            self.push_windows();
            return;
        }
        if !self.expanded && self.overlay.is_empty() {
            unsafe {
                let fg = GetForegroundWindow();
                if !fg.0.is_null() && fg != self.island_hwnd {
                    self.prev_foreground = fg;
                }
            }
        }
        self.overlay.clear();
        self.active_toast = None;

        let chosen = if let Some(p) = page {
            p.to_string()
        } else if self.shelf_on_next_open && !self.store.s.shelf_items.is_empty() {
            self.shelf_on_next_open = false;
            "shelf".to_string()
        } else {
            match self.store.s.open_to {
                1 => "home".to_string(),
                2 => {
                    let lp = self.store.s.last_page.clone();
                    if ALL_PAGES.contains(&lp.as_str()) {
                        lp
                    } else {
                        "home".to_string()
                    }
                }
                _ => {
                    // The page of whatever has the pill, by the pill's own rule: music while it
                    // plays (a running timer then waits in its bubble, which opens the timer
                    // itself), else a running timer.
                    if self.music_active_on_pill(Instant::now()) {
                        "media".to_string()
                    } else if self.timer.running {
                        "timer".to_string()
                    } else {
                        "home".to_string()
                    }
                }
            }
        };

        // "open to last page" landing on a To-do that is floating: fall back to Home
        let chosen = if chosen == "todo" && self.store.s.todo_float {
            "home".to_string()
        } else {
            chosen
        };
        if chosen != "home" && self.store.s.hidden_pages.contains(&chosen) {
            self.transient_page = Some(chosen.clone());
        }
        let prev_page = self.current_page.clone();
        self.current_page = chosen.clone();
        self.store.s.last_page = chosen.clone();
        self.expanded = true;
        self.pinned = self.pinned || pin;

        if let Some(mh) = &mut self.mouse_hook {
            mh.set_active(true);
        }

        if prev_page == "games" && chosen != "games" {
            self.games.on_page_hidden();
        } else if chosen == "games" {
            self.games.on_page_shown();
            self.push_games();
        }
        if chosen == "system" {
            self.refresh_stats();
        }
        if chosen == "ai" {
            if let Some(ai) = &self.ai {
                let prov = self.store.s.ai_provider.clone();
                if !self.ai_models_cache.contains_key(&prov) {
                    ai.fetch_models(&prov, &self.store.s);
                }
            }
            self.push_ai();
        }

        self.push_active_event();
        self.push_island();

        if chosen == "ai" && pin {
            qt::emit_focus("ai");
        } else if chosen == "todo" && pin {
            qt::emit_focus("todo");
        }
    }

    pub fn collapse(&mut self) {
        if !self.expanded && self.overlay.is_empty() {
            return;
        }
        if self.current_page == "games" {
            self.games.on_page_hidden();
        }
        // a password the user revealed goes back to dots once the island closes
        if self.clips.hide_all() {
            self.publish_shelf();
        }
        self.expanded = false;
        self.pinned = false;
        self.overlay.clear();
        self.transient_page = None;
        if let Some(mh) = &mut self.mouse_hook {
            mh.set_active(false);
        }
        self.pop_next_queued_toast();
        self.push_active_event();
        self.push_island();

        if !self.prev_foreground.0.is_null() && !self.settings_open && !self.wizard_open {
            unsafe {
                let _ = SetForegroundWindow(self.prev_foreground);
            }
        }
    }

    pub fn open_overlay(&mut self, mode: &str) {
        if !self.expanded && self.overlay.is_empty() {
            unsafe {
                let fg = GetForegroundWindow();
                if !fg.0.is_null() && fg != self.island_hwnd {
                    self.prev_foreground = fg;
                }
            }
        }
        self.expanded = false;
        self.pinned = true;
        self.active_toast = None;
        self.overlay = mode.to_string();
        if let Some(mh) = &mut self.mouse_hook {
            mh.set_active(true);
        }
        if mode == "launcher" {
            self.launcher_query.clear();
            self.launcher_sel = 0;
            self.push_launcher();
            self.push_island();
            qt::emit_focus("launcher");
        } else if mode == "wallpaper" {
            self.refresh_local_wallpapers();
            let prov_mismatch = self
                .wall
                .online_items
                .first()
                .map(|w| w.provider.as_str() != self.store.s.online_provider.as_str())
                .unwrap_or(false);
            if self.wall.tab == "online"
                && (self.wall.online_items.is_empty() || prov_mismatch)
                && !self.wall.online_loading
            {
                self.load_online_wallpapers(true);
            }
            self.push_wallpapers();
            self.push_island();
        }
    }

    pub fn refresh_local_wallpapers(&mut self) {
        self.wall.current_path = current_wallpaper_path();
        let files = list_local_wallpapers(&self.store.s.wallpaper_dir);
        self.wall.local_gen = self.wall.local_gen.wrapping_add(1);
        let gen = self.wall.local_gen;
        qt::remove_images_with_prefix("wall_local/");
        self.wall.local_files = files.clone();

        let sink = self.sink.clone();
        thread::spawn(move || {
            for (idx, p) in files.into_iter().enumerate() {
                if let Some(img) = load_local_wall_thumb(Path::new(&p), 360) {
                    sink.send(AppEvent::LocalWallThumb { gen, idx, img });
                }
            }
        });
    }

    pub fn invalidate_online_wallpapers(&mut self) {
        self.wall.online_gen = self.wall.online_gen.wrapping_add(1);
        self.wall.online_page = 1;
        self.wall.online_items.clear();
        self.wall.online_error.clear();
        self.wall.online_loading = false;
        self.wall.online_has_more = false;
        if self.overlay == "wallpaper" && self.wall.tab == "online" {
            self.load_online_wallpapers(true);
        } else {
            self.push_wallpapers();
        }
    }

    pub fn load_online_wallpapers(&mut self, reset: bool) {
        if self.wall.online_loading && !reset {
            return;
        }
        if reset {
            self.wall.online_gen = self.wall.online_gen.wrapping_add(1);
            self.wall.online_page = 1;
            self.wall.online_items.clear();
            self.wall.online_error.clear();
        } else {
            self.wall.online_page += 1;
        }
        self.wall.online_loading = true;
        let gen = self.wall.online_gen;
        let prov = self.store.s.online_provider.clone();
        let sort = self.store.s.online_sort;
        let q = self.wall.online_query.clone();
        let page = self.wall.online_page;
        let wh_key = crate::store::unprotect(&self.store.s.wallhaven_key_enc);
        let purity = purity_bits(&self.store.s);
        let cats = self.store.s.wallhaven_categories.clone();
        let atleast = self.store.s.wallhaven_atleast.clone();
        let sink = self.sink.clone();

        self.push_wallpapers();

        thread::spawn(move || {
            let res = crate::launcher::fetch_online_wallpapers(
                &prov, sort, &q, page, &wh_key, &purity, &cats, &atleast,
            );
            sink.send(AppEvent::OnlineWallsLoaded { gen, items: res });
        });
    }

    pub fn preview_welcome(&mut self) {
        let dt = Local::now();
        let hr = dt.hour();
        let (part, glyph, col) = match hr {
            5..=11 => ("morning", "\u{E706}", "#ff9f0a"),
            12..=17 => ("afternoon", "\u{E706}", "#ff6b35"),
            _ => (
                if hr >= 18 { "evening" } else { "night" },
                "\u{E708}",
                "#5e5ce6",
            ),
        };
        let uname = self.store.s.user_name.trim();
        let title = if !self.store.s.greeting_text.trim().is_empty() {
            self.store
                .s
                .greeting_text
                .replace("{name}", if uname.is_empty() { "friend" } else { uname })
        } else if uname.is_empty() {
            format!("Good {}", part)
        } else {
            format!("Good {}, {}", part, uname)
        };
        let open_n = self.store.todos.iter().filter(|t| !t.done).count();
        let sub = if open_n > 0 {
            format!(
                "{}  ·  {} open to-do{}",
                dt.format("%A, %B %-d"),
                open_n,
                if open_n == 1 { "" } else { "s" }
            )
        } else {
            dt.format("%A, %B %-d").to_string()
        };

        self.post_toast(ToastEvent {
            key: "welcome".into(),
            kind: "welcome".into(),
            priority: PRI_SYSTEM,
            queueable: true,
            duration_ms: 4500,
            glyph: glyph.into(),
            accent: col.into(),
            title,
            subtitle: sub,
            body: String::new(),
            app_name: String::new(),
            value: 0.0,
            value_text: String::new(),
            interactive_slider: String::new(),
            icon_url: String::new(),
            count: 1,
            started_at: Instant::now(),
            remain_ms: 4500,
            click_action: ToastAction::OpenPage("home"),
        });
    }

    pub fn trigger_party(&mut self) {
        let now = Instant::now();
        if self.party_until.map(|u| now < u).unwrap_or(false) {
            return;
        }
        self.party_until = Some(now + Duration::from_millis(4400));
        self.party_seed = self.party_seed.wrapping_add(1);
        if !self.store.s.easter_egg {
            self.store.s.easter_egg = true;
            self.store.save_settings();
            self.push_settings();
        }
        let uname = self.store.s.user_name.trim();
        let title = if uname.is_empty() {
            "You found the secret!".to_string()
        } else {
            format!("You found the secret, {}!", uname)
        };
        self.post_toast(ToastEvent {
            key: "party".into(),
            kind: "system".into(),
            priority: PRI_SYSTEM,
            queueable: true,
            duration_ms: 4200,
            glyph: "\u{E734}".into(),
            accent: RAINBOW[5].to_qml(),
            title,
            subtitle: "Thanks for exploring".into(),
            body: String::new(),
            app_name: String::new(),
            value: 0.0,
            value_text: String::new(),
            interactive_slider: String::new(),
            icon_url: String::new(),
            count: 1,
            started_at: now,
            remain_ms: 4200,
            click_action: ToastAction::None,
        });
        qt::emit_party(self.party_seed);
        self.push_island();
    }

    pub fn update_topology(&mut self) {
        if self.island_hwnd.0.is_null() {
            return;
        }
        let (mon, _work) = primary_monitor_rects();
        let dpr = unsafe { (GetDpiForWindow(self.island_hwnd) as f64 / 96.0).max(1.0) };
        let (ph, idle_w, act_w, _, _) = self.size_metrics();
        let scale = self.store.s.scale.clamp(0.6, 1.6);
        let half_w = ((idle_w.max(act_w) * 0.5 + 16.0) * scale * dpr).round() as i32;
        let cx = (mon.left + mon.right) / 2 + ((self.store.s.offset_x as f64) * dpr).round() as i32;
        let top_h = (((if self.store.s.style == 1 { 0.0 } else { 6.0 })
            + (self.store.s.offset_y.max(0) as f64)
            + ph
            + 6.0)
            * scale
            * dpr)
            .round() as i32;
        let zone = RECT {
            left: cx - half_w,
            top: mon.top,
            right: cx + half_w,
            bottom: mon.top + top_h,
        };
        let aux: Vec<HWND> = self.aux_hwnds.values().copied().collect();
        let (fs, overlap) = check_fullscreen_and_overlap(self.island_hwnd, &aux, zone);
        let eff_fs = self.fs_override.unwrap_or(fs);
        if eff_fs != self.fullscreen || overlap != self.window_overlap {
            self.fullscreen = eff_fs;
            self.window_overlap = overlap;
            self.push_island();
        }
    }

    fn drain_events(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            self.handle_app_event(ev);
        }
    }

    fn handle_app_event(&mut self, ev: AppEvent) {
        let now = Instant::now();
        match ev {
            AppEvent::Ipc(parts) => self.handle_ipc(&parts),
            AppEvent::HotkeyPressed(id) => {
                if let Some(act) = self.hotkeys.id_to_action.get(&id).cloned() {
                    self.execute_hotkey_action(&act);
                }
            }
            AppEvent::BounceHotkey => {
                if let Some(wk) = &mut self.winkeys {
                    if let Some(act) = wk.take_bounce_pending() {
                        let open_launch = wk.execute(&act, self.island_hwnd, &self.store.s);
                        if open_launch {
                            self.open_overlay("launcher");
                        }
                    }
                }
            }
            AppEvent::WinKeyAction(act) => {
                if let Some(wk) = &mut self.winkeys {
                    let open_launch = wk.execute(&act, self.island_hwnd, &self.store.s);
                    if open_launch {
                        self.open_overlay("launcher");
                    }
                }
            }
            AppEvent::ClipboardUpdated => {
                // read once: the history and the "Copied" notification both use it
                let copied = crate::clipboard::read_text();
                // history first, whatever the notification setting. A password (marked private by
                // the app that copied it) is kept too, but only ever shown as dots until revealed.
                if self.store.s.clip_history {
                    if let Some((text, secret)) = &copied {
                        if self.clips.push(text.clone(), *secret, Local::now()) {
                            self.publish_shelf();
                        }
                    }
                }
                if self.store.s.ev_clipboard
                    && now >= self.suppress_clip_until
                    && now.saturating_duration_since(self.last_clip_at)
                        >= Duration::from_millis(160)
                {
                    self.last_clip_at = now;
                    let shown = match &copied {
                        Some((_, true)) => Some((
                            "Password copied".to_string(),
                            format!("{}  ·  hidden", crate::clipboard::MASK),
                        )),
                        Some((text, false)) => Some((
                            "Copied".to_string(),
                            crate::clipboard::summary(text, false, 48),
                        )),
                        None => read_clipboard_summary().map(|s| ("Copied".to_string(), s)),
                    };
                    if let Some((title, sub)) = shown {
                        let acc = self.tokens().accent.to_qml();
                        self.post_toast(ToastEvent {
                            key: "clip".into(),
                            kind: "system".into(),
                            priority: PRI_NOTIFICATION,
                            queueable: false,
                            duration_ms: 1800,
                            glyph: "\u{E8C8}".into(),
                            accent: acc,
                            title,
                            subtitle: sub,
                            body: String::new(),
                            app_name: String::new(),
                            value: 0.0,
                            value_text: String::new(),
                            interactive_slider: String::new(),
                            icon_url: String::new(),
                            count: 1,
                            started_at: now,
                            remain_ms: 1800,
                            click_action: ToastAction::None,
                        });
                    }
                }
            }
            AppEvent::PowerBroadcast => {
                self.check_battery_events(true);
                // after a resume the reading can be hours old: refresh soon (once the network is
                // up). Wall-clock age, since Instant may not count the time asleep; and battery
                // ticks also land here, so a fresh reading is left alone.
                let stale = self.weather_fetched_at.map_or(true, |t| {
                    t.elapsed().map_or(true, |age| age >= Duration::from_secs(10 * 60))
                });
                let soon = Instant::now() + Duration::from_secs(8);
                if stale && self.weather_due > soon && !self.weather_loading {
                    self.weather_due = soon;
                }
            }
            AppEvent::DisplayChanged => {
                if self.store.s.ev_display {
                    let mons = unsafe { GetSystemMetrics(SM_CMONITORS).max(1) };
                    let acc = self.tokens().accent.to_qml();
                    let dur = self.store.s.system_ms.max(1500) as u64;
                    self.post_toast(ToastEvent {
                        key: "display".into(),
                        kind: "system".into(),
                        priority: PRI_SYSTEM,
                        queueable: true,
                        duration_ms: dur,
                        glyph: "\u{E7F4}".into(),
                        accent: acc,
                        title: "Displays changed".into(),
                        subtitle: format!(
                            "{} display{} connected",
                            mons,
                            if mons == 1 { "" } else { "s" }
                        ),
                        body: String::new(),
                        app_name: String::new(),
                        value: 0.0,
                        value_text: String::new(),
                        interactive_slider: String::new(),
                        icon_url: String::new(),
                        count: 1,
                        started_at: now,
                        remain_ms: dur,
                        click_action: ToastAction::None,
                    });
                }
                self.update_topology();
            }
            AppEvent::AudioRehook => {
                if let Some(a) = &mut self.audio {
                    a.rehook();
                }
            }
            AppEvent::VolumeChanged { level, muted } => {
                if let Some(a) = &mut self.audio {
                    a.level = level;
                    a.muted = muted;
                }
                // keep the Media page's volume slider in step with keys, the tray flyout, other apps…
                if self.expanded && self.current_page == "media" {
                    self.push_media();
                }
                if self.store.s.ev_volume && now >= self.suppress_osd_until {
                    self.show_volume_osd(level, muted);
                }
            }
            AppEvent::MicMuteChanged { muted } => {
                if self.store.s.ev_mic {
                    let t = self.tokens();
                    let dur = self.store.s.system_ms.max(1500) as u64;
                    self.post_toast(ToastEvent {
                        key: "mic".into(),
                        kind: "system".into(),
                        priority: PRI_SYSTEM,
                        queueable: false,
                        duration_ms: dur,
                        glyph: if muted { "\u{F781}" } else { "\u{E720}" }.into(),
                        accent: if muted {
                            t.red.to_qml()
                        } else {
                            t.green.to_qml()
                        },
                        title: if muted {
                            "Microphone muted".into()
                        } else {
                            "Microphone on".into()
                        },
                        subtitle: String::new(),
                        body: String::new(),
                        app_name: String::new(),
                        value: 0.0,
                        value_text: String::new(),
                        interactive_slider: String::new(),
                        icon_url: String::new(),
                        count: 1,
                        started_at: now,
                        remain_ms: dur,
                        click_action: ToastAction::None,
                    });
                }
            }
            AppEvent::BrightnessChanged(b) => {
                if self.store.s.ev_brightness && now >= self.suppress_osd_until {
                    self.show_brightness_osd(b);
                }
            }
            AppEvent::NetworkChanged { state, ssid } => {
                if self.store.s.ev_network {
                    let t = self.tokens();
                    let dur = self.store.s.system_ms.max(1500) as u64;
                    let (glyph, col, title, sub) = match state.as_str() {
                        "wifi" => ("\u{E701}", t.accent.to_qml(), "Wi-Fi connected", ssid),
                        "eth" => (
                            "\u{E839}",
                            t.accent.to_qml(),
                            "Ethernet connected",
                            String::new(),
                        ),
                        _ => (
                            "\u{F384}",
                            t.red.to_qml(),
                            "Disconnected",
                            "No internet connection".to_string(),
                        ),
                    };
                    self.post_toast(ToastEvent {
                        key: "net".into(),
                        kind: "system".into(),
                        priority: PRI_SYSTEM,
                        queueable: true,
                        duration_ms: dur,
                        glyph: glyph.into(),
                        accent: col,
                        title: title.into(),
                        subtitle: sub,
                        body: String::new(),
                        app_name: String::new(),
                        value: 0.0,
                        value_text: String::new(),
                        interactive_slider: String::new(),
                        icon_url: String::new(),
                        count: 1,
                        started_at: now,
                        remain_ms: dur,
                        click_action: ToastAction::None,
                    });
                }
            }
            AppEvent::BluetoothChanged { name, connected } => {
                if self.store.s.ev_bluetooth {
                    let t = self.tokens();
                    let dur = self.store.s.system_ms.max(1500) as u64;
                    self.post_toast(ToastEvent {
                        key: format!("bt:{}", name),
                        kind: "system".into(),
                        priority: PRI_SYSTEM,
                        queueable: true,
                        duration_ms: dur,
                        glyph: "\u{E702}".into(),
                        accent: if connected {
                            t.accent.to_qml()
                        } else {
                            t.hover.to_qml()
                        },
                        title: if connected {
                            "Connected".into()
                        } else {
                            "Disconnected".into()
                        },
                        subtitle: name,
                        body: String::new(),
                        app_name: String::new(),
                        value: 0.0,
                        value_text: String::new(),
                        interactive_slider: String::new(),
                        icon_url: String::new(),
                        count: 1,
                        started_at: now,
                        remain_ms: dur,
                        click_action: ToastAction::None,
                    });
                }
            }
            AppEvent::MediaUpdated(snap) => {
                let was_playing = self.media.playing;
                if was_playing && !snap.playing {
                    self.media_paused_at = Some(now);
                } else if snap.playing {
                    self.media_paused_at = None;
                }

                let new_track_key = format!("{}|{}", snap.title, snap.artist);
                let track_changed = self.media_init
                    && snap.playing
                    && !snap.title.is_empty()
                    && new_track_key != self.last_track_key;
                if !snap.title.is_empty() {
                    self.last_track_key = new_track_key;
                }
                self.media_init = true;

                // Only publish artwork when it actually changed. The media service re-sends the same
                // cached Arc on every refresh (~1 Hz); bumping the revision each time made QML reload
                // the album art image over and over.
                let art_changed = match (&snap.art, &self.media.art) {
                    (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                    (None, None) => false,
                    _ => true,
                };
                if art_changed {
                    if let Some(art) = &snap.art {
                        self.media_art_rev = self.media_art_rev.wrapping_add(1);
                        qt::set_image("media_art", art.clone());
                    }
                    if let Some(amb) = &snap.ambient_art {
                        qt::set_image("media_ambient", amb.clone());
                    }
                }
                // The service re-sends a snapshot about once a second even when nothing changed.
                // Keep the fresh timeline, but only re-publish (the whole island slice included)
                // when something visible moved: a jump in position (seek) counts, steady playback
                // doesn't since the UI interpolates it.
                let visible_changed = {
                    let o = &self.media;
                    let n = &snap;
                    let expected_pos = self.interpolated_media_pos(now);
                    art_changed
                        || o.has_session != n.has_session
                        || o.session_count != n.session_count
                        || o.has_media != n.has_media
                        || o.playing != n.playing
                        || o.title != n.title
                        || o.artist != n.artist
                        || o.source_name != n.source_name
                        || o.art_color != n.art_color
                        || o.position_estimated != n.position_estimated
                        || (o.duration_secs - n.duration_secs).abs() > 0.5
                        || (n.position_secs - expected_pos).abs() > 1.5
                };
                self.media = snap;
                if visible_changed {
                    self.push_media();
                    self.push_island();
                }

                if track_changed && self.store.s.ev_track && !self.expanded {
                    let dur = self.store.s.track_ms.max(1500) as u64;
                    let icon_url = if self.media.art.is_some() {
                        format!("image://di/media_art?v={}", self.media_art_rev)
                    } else {
                        String::new()
                    };
                    self.post_toast(ToastEvent {
                        key: "track".into(),
                        kind: "track".into(),
                        priority: PRI_TRACK,
                        queueable: false,
                        duration_ms: dur,
                        glyph: "\u{E8D6}".into(),
                        accent: self.media.art_color.to_qml(),
                        title: self.media.title.clone(),
                        subtitle: self.media.artist.clone(),
                        body: String::new(),
                        app_name: String::new(),
                        value: 0.0,
                        value_text: String::new(),
                        interactive_slider: String::new(),
                        icon_url,
                        count: 1,
                        started_at: now,
                        remain_ms: dur,
                        click_action: ToastAction::OpenPage("media"),
                    });
                }
            }
            AppEvent::MediaSessionsCount(cnt) => {
                self.media.session_count = cnt;
                self.push_media();
            }
            AppEvent::AppNotification {
                app,
                aumid,
                title,
                body,
                icon,
            } => {
                if !self.store.s.ev_apps {
                    return;
                }
                let app_low = app.to_ascii_lowercase();
                if self.store.s.notify_muted.iter().any(|m| {
                    let mt = m.trim().to_ascii_lowercase();
                    !mt.is_empty() && app_low.contains(&mt)
                }) {
                    return;
                }
                if self.store.s.do_not_disturb {
                    self.dnd_missed += 1;
                    return;
                }
                let mut icon_url = String::new();
                if let Some(img) = icon {
                    self.event_icon_rev = self.event_icon_rev.wrapping_add(1);
                    let k = format!("event_icon/{}", self.event_icon_rev);
                    qt::set_image(k.clone(), Arc::new(img));
                    icon_url = format!("image://di/{}", k);
                }
                let (shown_title, shown_body) = if self.store.s.notify_show_text {
                    (title, body)
                } else {
                    (app.clone(), "New notification".to_string())
                };
                let dur = self.store.s.app_notify_ms.max(1500) as u64;
                let key = format!(
                    "app:{}",
                    if aumid.is_empty() {
                        app.as_str()
                    } else {
                        aumid.as_str()
                    }
                );
                let acc = self.tokens().accent.to_qml();
                self.post_toast(ToastEvent {
                    key,
                    kind: "notify".into(),
                    priority: PRI_NOTIFICATION,
                    queueable: true,
                    duration_ms: dur,
                    glyph: "\u{EA8F}".into(),
                    accent: acc,
                    title: shown_title,
                    subtitle: String::new(),
                    body: shown_body,
                    app_name: app.clone(),
                    value: 0.0,
                    value_text: String::new(),
                    interactive_slider: String::new(),
                    icon_url,
                    count: 1,
                    started_at: now,
                    remain_ms: dur,
                    click_action: ToastAction::OpenApp { aumid, app },
                });
            }
            AppEvent::NotifyStatus(st) => {
                self.notify_status = st;
                self.push_settings();
            }
            AppEvent::OutsideMouseDown { x, y } => {
                if (self.expanded || !self.overlay.is_empty()) && !self.island_hwnd.0.is_null() {
                    unsafe {
                        // 1. If the click hit any window belonging to our own process
                        //    (IslandWindow when !WS_EX_TRANSPARENT, context menu, Settings, or Wizard),
                        //    it is NOT an outside click.
                        let hit_hwnd = WindowFromPoint(windows::Win32::Foundation::POINT { x, y });
                        if !hit_hwnd.0.is_null() {
                            let mut hit_pid = 0u32;
                            GetWindowThreadProcessId(hit_hwnd, Some(&mut hit_pid));
                            if hit_pid == std::process::id() {
                                return;
                            }
                        }

                        // 2. Also guard against rapid clicks while the island is morphing or resizing
                        //    between pages of different heights.
                        let mut wr = RECT::default();
                        if GetWindowRect(self.island_hwnd, &mut wr).is_ok() {
                            let dpr =
                                (GetDpiForWindow(self.island_hwnd) as f64 / 96.0).max(1.0);
                            let (ix, iy, iw, ih) = self.interactive_rect_logical;
                            let left = wr.left + ((ix - 14.0) * dpr) as i32;
                            let top = wr.top + ((iy - 14.0) * dpr) as i32;
                            let right = left + ((iw + 28.0) * dpr) as i32;
                            let bottom = top + ((ih + 42.0) * dpr) as i32;
                            if x < left || x > right || y < top || y > bottom {
                                self.collapse();
                            }
                        }
                    }
                }
            }
            AppEvent::WindowTopologyChanged => {
                self.update_topology();
            }
            AppEvent::AppsIndexed(list) => {
                self.apps.set_indexed(list);
                if let Some(ms) = &self.media_svc {
                    ms.update_aumid_names(self.apps.aumid_names.clone());
                }
                self.push_settings();
                if self.overlay == "launcher" {
                    self.push_launcher();
                }
            }
            AppEvent::AppIconsBatch(batch) => {
                for &(idx, ref img) in &batch {
                    qt::set_image(format!("app/{}", idx), Arc::new(img.clone()));
                }
                self.apps.apply_icon_batch(batch);
                if self.overlay == "launcher" {
                    self.push_launcher();
                }
            }
            AppEvent::WallpaperApplied {
                path,
                announce,
                thumb: _,
                seed,
            } => {
                self.wall.current_path = path.clone();
                self.wall_seed = seed;
                if self.store.s.palette == "wallpaper" {
                    self.push_theme();
                }
                if self.overlay == "wallpaper" {
                    self.push_wallpapers();
                }
                if announce {
                    let fname = Path::new(&path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Wallpaper")
                        .to_string();
                    let acc = self.tokens().accent.to_qml();
                    self.post_toast(ToastEvent {
                        key: "wall".into(),
                        kind: "system".into(),
                        priority: PRI_SYSTEM,
                        queueable: true,
                        duration_ms: 2600,
                        glyph: "\u{E91B}".into(),
                        accent: acc,
                        title: "Wallpaper applied".into(),
                        subtitle: fname,
                        body: String::new(),
                        app_name: String::new(),
                        value: 0.0,
                        value_text: String::new(),
                        interactive_slider: String::new(),
                        icon_url: String::new(),
                        count: 1,
                        started_at: now,
                        remain_ms: 2600,
                        click_action: ToastAction::None,
                    });
                }
            }
            AppEvent::LocalWallThumb { gen, idx, img } => {
                if gen == self.wall.local_gen {
                    qt::set_image(format!("wall_local/{}/{}", gen, idx), Arc::new(img));
                    if self.overlay == "wallpaper" {
                        self.push_wallpapers();
                    }
                }
            }
            AppEvent::OnlineWallsLoaded { gen, items } => {
                if gen == self.wall.online_gen {
                    self.wall.online_loading = false;
                    match items {
                        Ok((list, more)) => {
                            crate::app_info::log_trace(&format!(
                                "online_walls loaded prov={} count={} nsfw={} purity={} more={}",
                                list.first().map(|w| w.provider.as_str()).unwrap_or("-"),
                                list.len(),
                                list.iter().filter(|w| w.nsfw).count(),
                                purity_bits(&self.store.s),
                                more
                            ));
                            self.wall.online_has_more = more;
                            let queue: Arc<std::sync::Mutex<std::collections::VecDeque<(String, String, String, bool)>>> =
                                Arc::new(std::sync::Mutex::new(
                                    list.iter()
                                        .filter(|w| !qt::has_image(&format!("wall_online/{}/{}", w.provider, w.id)))
                                        .map(|w| (w.provider.clone(), w.id.clone(), w.thumb.clone(), w.nsfw))
                                        .collect(),
                                ));
                            self.wall.online_items.extend(list);

                            let workers = 6usize;
                            for _ in 0..workers {
                                let q = Arc::clone(&queue);
                                let sink = self.sink.clone();
                                thread::spawn(move || loop {
                                    let job = {
                                        let Ok(mut g) = q.lock() else { break };
                                        g.pop_front()
                                    };
                                    let Some((prov, id, url, nsfw)) = job else { break };
                                    if let Some(img) = crate::launcher::fetch_online_thumb(&url) {
                                        let blurred = if nsfw { Some(img.blurred(18)) } else { None };
                                        sink.send(AppEvent::OnlineWallThumb {
                                            gen,
                                            provider: prov,
                                            id,
                                            img,
                                            blurred,
                                        });
                                    }
                                });
                            }
                        }
                        Err(e) => {
                            self.wall.online_error = e;
                        }
                    }
                    if self.overlay == "wallpaper" {
                        self.push_wallpapers();
                    }
                }
            }
            AppEvent::OnlineWallThumb {
                gen,
                provider,
                id,
                img,
                blurred,
            } => {
                crate::app_info::log_trace(&format!("online_thumb ok {}/{}", provider, id));
                qt::set_image(format!("wall_online/{}/{}", provider, id), Arc::new(img));
                if let Some(b) = blurred {
                    qt::set_image(
                        format!("wall_online_blur/{}/{}", provider, id),
                        Arc::new(b),
                    );
                }
                if gen == self.wall.online_gen && self.overlay == "wallpaper" {
                    self.push_wallpapers();
                }
            }
            AppEvent::OnlineWallDownloadProgress { provider, id, frac } => {
                self.wall
                    .download_prog
                    .insert(format!("{}:{}", provider, id), frac);
                if self.overlay == "wallpaper" {
                    self.push_wallpapers();
                }
            }
            AppEvent::OnlineWallDownloaded {
                provider,
                id,
                apply,
                result,
            } => {
                self.wall
                    .download_prog
                    .remove(&format!("{}:{}", provider, id));
                match result {
                    Ok(saved_path) => {
                        if apply {
                            crate::launcher::apply_wallpaper_async(
                                saved_path,
                                self.store.s.wallpaper_fit,
                                true,
                                self.sink.clone(),
                            );
                        } else {
                            self.wall.online_error = "Saved to wallpaper folder".to_string();
                        }
                    }
                    Err(e) => {
                        self.wall.online_error = e;
                    }
                }
                if self.overlay == "wallpaper" {
                    self.push_wallpapers();
                }
            }
            AppEvent::AiStatusUpdated(map) => {
                if let Some(ai) = &mut self.ai {
                    ai.statuses = map;
                }
                if self.ai_status_checking {
                    self.ai_status_checking = false;
                    self.ai_status_checked_at = Local::now().format("%H:%M:%S").to_string();
                }
                self.push_ai();
            }
            AppEvent::AiThinking => {
                self.ai_thinking = true;
                self.push_ai();
            }
            AppEvent::AiStreamDelta(delta) => {
                self.ai_thinking = false;
                self.ai_stream_buf.push_str(&delta);
                if now.saturating_duration_since(self.ai_last_stream_push)
                    >= Duration::from_millis(65)
                {
                    self.ai_last_stream_push = now;
                    self.push_ai();
                }
            }
            AppEvent::AiDone {
                provider,
                model,
                method,
                reply,
                blocks,
                new_session,
                err,
                action,
            } => {
                self.ai_thinking = false;
                self.ai_stream_buf.clear();
                self.ai_error = if action == "cancelled" {
                    String::new()
                } else {
                    err.clone().unwrap_or_default()
                };
                if let Some(ai) = &mut self.ai {
                    ai.complete_turn(provider, model, method, reply, blocks, new_session, &err);
                }
                self.push_ai();
            }
            AppEvent::AiModelsLoaded { provider, models } => {
                self.ai_models_cache.insert(provider, models);
                self.push_ai();
            }
            AppEvent::AiUsageLoaded { provider, usage } => {
                self.ai_usage_cache.insert(provider, usage);
                self.push_ai();
            }
            AppEvent::SudokuGenerated { diff: _, sol, puz } => {
                self.games.apply_sudoku_generated(sol, puz);
                self.push_games();
                self.push_island();
            }
            AppEvent::CpuTempRead(t) => {
                self.sys_stats.finish_temp_read(t);
                if self.expanded && self.current_page == "system" {
                    self.push_stats();
                }
            }
            AppEvent::UpdaterStateChanged => {
                self.push_windows();
            }
            AppEvent::UpdaterAutoFound(ver) => {
                if self.store.s.update_notified != ver {
                    self.store.s.update_notified = ver.clone();
                    self.store.save_settings();
                    let acc = self.tokens().accent.to_qml();
                    self.post_toast(ToastEvent {
                        key: "update-avail".into(),
                        kind: "system".into(),
                        priority: PRI_SYSTEM,
                        queueable: true,
                        duration_ms: 5000,
                        glyph: "\u{E896}".into(),
                        accent: acc,
                        title: format!("Dynamic Island v{} is available", ver),
                        subtitle: "Click to open Settings → About".into(),
                        body: String::new(),
                        app_name: String::new(),
                        value: 0.0,
                        value_text: String::new(),
                        interactive_slider: String::new(),
                        icon_url: String::new(),
                        count: 1,
                        started_at: now,
                        remain_ms: 5000,
                        click_action: ToastAction::OpenSettings("about"),
                    });
                }
            }
            AppEvent::UpdaterRestart => {
                self.restart_app();
            }
            AppEvent::WeatherLoaded { gen, res } => {
                if gen != self.weather_gen {
                    return; // asked for a city / unit that has changed since
                }
                self.weather_loading = false;
                let now = Instant::now();
                match res {
                    Ok(w) => {
                        self.weather = Some(w);
                        self.weather_fetched_at = Some(std::time::SystemTime::now());
                        self.weather_error.clear();
                        self.weather_due = now + WEATHER_REFRESH;
                    }
                    Err(e) => {
                        // keep showing the last reading for a while; retry sooner
                        self.weather_error = e;
                        self.weather_due = now + WEATHER_RETRY;
                    }
                }
                self.push_island();
                self.push_settings();
            }
            AppEvent::PrivacyChanged(p) => {
                crate::app_info::log_trace(&format!(
                    "privacy: camera {:?} microphone {:?}",
                    p.camera, p.mic
                ));
                // the first reading is the state we started in, not something that just happened
                if let Some(old) = self.privacy.take() {
                    if self.store.s.ev_privacy {
                        let new_cam: Vec<&String> =
                            p.camera.iter().filter(|a| !old.camera.contains(a)).collect();
                        let new_mic: Vec<&String> =
                            p.mic.iter().filter(|a| !old.mic.contains(a)).collect();
                        // one note per change: the camera (which usually brings the mic along) wins
                        let note = if !new_cam.is_empty() {
                            let with_mic = new_cam.iter().any(|a| p.mic.contains(a));
                            Some((
                                "\u{E714}",
                                self.tokens().green.to_qml(),
                                if with_mic { "Camera and microphone on" } else { "Camera on" },
                                new_cam,
                            ))
                        } else if !new_mic.is_empty() {
                            Some((
                                "\u{E720}",
                                self.tokens().orange.to_qml(),
                                "Microphone on",
                                new_mic,
                            ))
                        } else {
                            None
                        };
                        if let Some((glyph, accent, title, apps)) = note {
                            let names: Vec<&str> = apps.iter().map(|s| s.as_str()).collect();
                            let dur = self.store.s.system_ms.max(1500) as u64;
                            self.post_toast(ToastEvent {
                                key: "privacy".into(),
                                kind: "system".into(),
                                priority: PRI_SYSTEM,
                                queueable: true,
                                duration_ms: dur,
                                glyph: glyph.into(),
                                accent,
                                title: title.into(),
                                subtitle: format!("Used by {}", names.join(", ")),
                                body: String::new(),
                                app_name: String::new(),
                                value: 0.0,
                                value_text: String::new(),
                                interactive_slider: String::new(),
                                icon_url: String::new(),
                                count: 1,
                                started_at: now,
                                remain_ms: dur,
                                click_action: ToastAction::None,
                            });
                        }
                    }
                }
                self.privacy = Some(p);
                self.push_island();
            }
            AppEvent::LyricsLoaded { gen, res } => {
                if gen != self.lyrics_gen {
                    return;
                }
                self.lyrics_loading = false;
                match res {
                    Ok(l) => {
                        // a day of listening is a few hundred songs: start over rather than grow
                        if self.lyrics_cache.len() >= 300 {
                            self.lyrics_cache.clear();
                        }
                        self.lyrics_cache.insert(self.lyrics_key.clone(), l.clone());
                        self.set_lyrics(l);
                    }
                    Err(e) => {
                        // try again later while the same song is on
                        self.lyrics_state = "error";
                        self.lyrics_error = e;
                        self.lyrics_due = Some(now + Duration::from_secs(45));
                    }
                }
                self.push_lyrics();
                self.push_island();
            }
        }
    }

    fn set_lyrics(&mut self, l: Option<crate::lyrics::Lyrics>) {
        use crate::lyrics::Lyrics;
        self.lyrics_state = match &l {
            Some(Lyrics::Synced(_)) => "synced",
            Some(Lyrics::Plain(_)) => "plain",
            Some(Lyrics::Instrumental) => "instrumental",
            None => "none",
        };
        self.lyrics_error.clear();
        self.lyrics_due = None;
        self.lyrics_text_w = match &l {
            Some(Lyrics::Synced(lines)) => crate::lyrics::typical_width(lines, PILL_LYRIC_PX),
            _ => 0.0,
        };
        self.lyrics = l;
        self.drop_pill_lyric();
    }

    /// On quit: where the song is, so a restart mid-song carries on from there while the player
    /// reports no timeline (see `media::ResumePoint`).
    pub fn save_media_resume(&self) {
        let m = &self.media;
        if m.has_session && m.has_media && !m.title.is_empty() && m.duration_secs > 1.0 {
            crate::services::media::save_resume(
                &m.title,
                &m.artist,
                self.interpolated_media_pos(Instant::now()),
                m.duration_secs,
                m.playing,
            );
        }
    }

    /// The timing nudge for the song that's on (seconds; + = the words come later). Set with the
    /// − / + buttons in the Media page's lyrics view and kept per song.
    pub fn song_lyrics_offset(&self) -> f64 {
        self.store
            .s
            .lyrics_offsets
            .get(&self.lyrics_key)
            .copied()
            .unwrap_or(0.0)
    }

    /// How much later the words come in all: the song's own nudge plus the timing for every song
    /// (Settings → Pages → Media lyrics).
    pub fn lyrics_offset(&self) -> f64 {
        self.song_lyrics_offset() + self.store.s.lyrics_delay
    }

    /// Moves this song's lyrics `delta` seconds later (or earlier, negative); 0 resets.
    pub fn nudge_lyrics(&mut self, delta: f64, reset: bool) {
        if self.lyrics_key.is_empty() {
            return;
        }
        let cur = self.song_lyrics_offset();
        let next = if reset {
            0.0
        } else {
            ((cur + delta) * 20.0).round() / 20.0
        }
        .clamp(-15.0, 15.0);
        let offsets = &mut self.store.s.lyrics_offsets;
        if next.abs() < 0.01 {
            offsets.remove(&self.lyrics_key);
        } else {
            // a long listening history of nudges: start over rather than grow without end
            if offsets.len() >= 300 && !offsets.contains_key(&self.lyrics_key) {
                offsets.clear();
            }
            offsets.insert(self.lyrics_key.clone(), next);
        }
        // several clicks in a row are one write
        self.settings_save_due = Some(Instant::now() + Duration::from_millis(800));
        self.push_lyrics();
        self.update_pill_lyric(Instant::now());
    }

    /// The pill's line no longer belongs to the lyrics that are loaded: show the title until the
    /// next tick picks the line again (an old index must never reach new lines).
    fn drop_pill_lyric(&mut self) {
        if self.pill_lyric.take().is_some() {
            self.pill_lyric_seq = self.pill_lyric_seq.wrapping_add(1);
        }
    }

    /// Lyrics ride on the closed pill: on in Settings, synced lyrics for this song, and music has
    /// the pill (the pill is then sized for the song's lines and shows the one being sung).
    pub fn lyrics_on_pill(&self, now: Instant) -> bool {
        let s = &self.store.s;
        s.lyrics
            && s.lyrics_on_pill
            && matches!(self.lyrics, Some(crate::lyrics::Lyrics::Synced(_)))
            && self.music_active_on_pill(now)
    }

    /// Picks the pill's line for this moment; re-publishes the island only when it changes (every
    /// few seconds while someone sings, never per tick).
    fn update_pill_lyric(&mut self, now: Instant) {
        // Followed while the pill (or the open island, so it's ready the moment it closes) could
        // show it; not while the island is tucked into the tab over a fullscreen app, where it
        // would only re-publish the island for nothing.
        let tucked = self.want_mini() && !self.mini_reveal;
        let want = match &self.lyrics {
            Some(crate::lyrics::Lyrics::Synced(lines)) if self.lyrics_on_pill(now) && !tucked => {
                let pos = self.interpolated_media_pos(now) + LYRIC_LEAD_SECS - self.lyrics_offset();
                crate::lyrics::pill_line(lines, pos)
            }
            _ => None,
        };
        if want != self.pill_lyric {
            if crate::app_info::debug_enabled() {
                // DI_DEBUG: when each line showed, against the media position (timing checks)
                let line = match (&self.lyrics, want) {
                    (Some(crate::lyrics::Lyrics::Synced(lines)), Some(i)) => lines.get(i),
                    _ => None,
                };
                crate::app_info::log_trace(&format!(
                    "pill lyric {:?} t={:.2} pos={:.3} \"{}\"",
                    want,
                    line.map_or(-1.0, |l| l.t),
                    self.interpolated_media_pos(now),
                    line.map_or("", |l| l.text.as_str())
                ));
            }
            self.pill_lyric = want;
            self.pill_lyric_seq = self.pill_lyric_seq.wrapping_add(1);
            self.push_island();
        }
    }

    /// Follows the song that's on: a new song drops the old lyrics and, after a short settle (quick
    /// skips aren't looked up; the length often arrives a moment after the title), looks it up.
    pub fn maybe_fetch_lyrics(&mut self, now: Instant) {
        let m = &self.media;
        let key = if m.has_session && m.has_media && !m.title.trim().is_empty() {
            format!("{}|{}", m.title.trim(), m.artist.trim())
        } else {
            String::new()
        };
        if key != self.lyrics_key {
            self.lyrics_key = key;
            self.lyrics_key_at = now;
            self.lyrics_gen = self.lyrics_gen.wrapping_add(1);
            self.lyrics_loading = false;
            self.lyrics = None;
            self.lyrics_text_w = 0.0;
            self.drop_pill_lyric();
            self.lyrics_error.clear();
            if self.lyrics_key.is_empty() || !self.store.s.lyrics {
                self.lyrics_state = "off";
                self.lyrics_due = None;
            } else if let Some(hit) = self.lyrics_cache.get(&self.lyrics_key).cloned() {
                self.set_lyrics(hit);
            } else {
                self.lyrics_state = "loading";
                self.lyrics_due = Some(now + Duration::from_millis(1200));
            }
            self.push_lyrics();
            // the pill drops (or, from the cache, takes) its lyrics width with the song
            self.push_island();
        }
        if !self.store.s.lyrics || self.lyrics_loading || self.lyrics_key.is_empty() {
            return;
        }
        let Some(due) = self.lyrics_due else { return };
        if now < due {
            return;
        }
        // The length tells this cut of the song from others (a video with a longer intro has
        // different timing). Players often report it a moment after the title: wait up to 6 s.
        if self.media.duration_secs <= 1.0
            && now.saturating_duration_since(self.lyrics_key_at) < Duration::from_secs(6)
        {
            self.lyrics_due = Some(now + Duration::from_millis(400));
            return;
        }
        self.lyrics_due = None;
        self.lyrics_loading = true;
        if self.lyrics_state != "loading" {
            self.lyrics_state = "loading";
            self.push_lyrics();
        }
        let (title, artist) = (self.media.title.clone(), self.media.artist.clone());
        let dur = self.media.duration_secs;
        let sink = self.sink.clone();
        let gen = self.lyrics_gen;
        thread::spawn(move || {
            let res = crate::lyrics::fetch(&title, &artist, dur);
            sink.send(AppEvent::LyricsLoaded { gen, res });
        });
    }

    /// The Lyrics setting changed: start over for the song that's on.
    pub fn reset_lyrics(&mut self) {
        if !self.store.s.lyrics {
            self.lyrics_cache.clear();
        }
        // forget the key so the next tick treats the current song as new
        self.lyrics_key = "\u{0}".into();
        self.maybe_fetch_lyrics(Instant::now());
    }

    /// The Lyrics slice: re-sent only when the song or what was found changes (the Media page works
    /// out the current line from the media position itself).
    pub fn push_lyrics(&self) {
        use crate::lyrics::Lyrics;
        let (lines, plain) = match &self.lyrics {
            Some(Lyrics::Synced(ls)) => (
                ls.iter()
                    .map(|l| json!({ "t": (l.t * 100.0).round() / 100.0, "text": l.text }))
                    .collect::<Vec<_>>(),
                String::new(),
            ),
            Some(Lyrics::Plain(p)) => (Vec::new(), p.clone()),
            _ => (Vec::new(), String::new()),
        };
        qt::set_slice(
            SliceId::Lyrics,
            &json!({
                "enabled": self.store.s.lyrics,
                "state": if self.store.s.lyrics { self.lyrics_state } else { "disabled" },
                "key": self.lyrics_key,
                "gen": self.lyrics_gen,
                "lines": lines,
                "plain": plain,
                "error": self.lyrics_error,
                // how much later the words come (+): the page takes it off the media position;
                // `songOffset` is this song's own nudge (shown beside its − / +)
                "offset": self.lyrics_offset(),
                "songOffset": self.song_lyrics_offset(),
            }),
        );
    }

    /// Home's weather chip: `{ show: false }` until there is a reading for the city that's set.
    pub fn weather_json(&self) -> Value {
        use crate::weather::{deg, describe};
        match &self.weather {
            Some(w) if !self.store.s.weather_city.trim().is_empty() => {
                let (label, icon) = describe(w.code, w.is_day);
                let hilo = format!("H {} · L {}", deg(w.hi), deg(w.lo));
                let rain = w
                    .rain_chance
                    .filter(|&p| p >= 20)
                    .map(|p| format!("{}% rain", p))
                    .unwrap_or_default();
                let detail = if rain.is_empty() {
                    hilo.clone()
                } else {
                    format!("{} · {}", hilo, rain)
                };
                json!({
                    "show": true,
                    "temp": deg(w.temp),
                    "feels": deg(w.feels),
                    "label": label,
                    "icon": icon,
                    // the parts Home lays out ("H 32° · L 25°", "40% rain" or "")
                    "hilo": hilo,
                    "rain": rain,
                    "detail": detail,
                    "place": w.place,
                    "isDay": w.is_day,
                })
            }
            _ => json!({ "show": false }),
        }
    }

    /// Fetches the weather in the background when it's due (and a city is set).
    pub fn maybe_fetch_weather(&mut self, now: Instant) {
        let city = self.store.s.weather_city.trim().to_string();
        if city.is_empty() || self.weather_loading || now < self.weather_due {
            return;
        }
        self.weather_loading = true;
        let f = self.store.s.weather_fahrenheit;
        let sink = self.sink.clone();
        let gen = self.weather_gen;
        thread::spawn(move || {
            let res = crate::weather::fetch(&city, f);
            sink.send(AppEvent::WeatherLoaded { gen, res });
        });
    }

    /// The city or unit changed: drop the old reading and fetch again now.
    pub fn reset_weather(&mut self) {
        self.weather_gen = self.weather_gen.wrapping_add(1);
        self.weather_loading = false;
        self.weather = None;
        self.weather_error.clear();
        self.weather_due = Instant::now();
        self.push_island();
        self.push_settings();
    }

    pub fn show_volume_osd(&mut self, level: f32, muted: bool) {
        let pct = (level * 100.0).round() as i32;
        let glyph = if muted || pct <= 0 {
            "\u{E74F}"
        } else if pct <= 33 {
            "\u{E993}"
        } else if pct <= 66 {
            "\u{E994}"
        } else {
            "\u{E995}"
        };
        let dur = self.store.s.osd_ms.max(800) as u64;
        let acc = self.tokens().accent.to_qml();
        self.post_toast(ToastEvent {
            key: "osd-volume".into(),
            kind: "osd".into(),
            priority: PRI_OSD,
            queueable: false,
            duration_ms: dur,
            glyph: glyph.into(),
            accent: acc,
            title: "Volume".into(),
            subtitle: String::new(),
            body: String::new(),
            app_name: String::new(),
            value: if muted { 0.0 } else { level as f64 },
            value_text: if muted {
                "—".into()
            } else {
                pct.to_string()
            },
            interactive_slider: "volume".into(),
            icon_url: String::new(),
            count: 1,
            started_at: Instant::now(),
            remain_ms: dur,
            click_action: ToastAction::None,
        });
    }

    pub fn show_brightness_osd(&mut self, pct: i32) {
        let p = pct.clamp(0, 100);
        let dur = self.store.s.osd_ms.max(800) as u64;
        let acc = self.tokens().accent.to_qml();
        self.post_toast(ToastEvent {
            key: "osd-brightness".into(),
            kind: "osd".into(),
            priority: PRI_OSD,
            queueable: false,
            duration_ms: dur,
            glyph: "\u{E706}".into(),
            accent: acc,
            title: "Brightness".into(),
            subtitle: String::new(),
            body: String::new(),
            app_name: String::new(),
            value: (p as f64) / 100.0,
            value_text: p.to_string(),
            interactive_slider: "brightness".into(),
            icon_url: String::new(),
            count: 1,
            started_at: Instant::now(),
            remain_ms: dur,
            click_action: ToastAction::None,
        });
    }

    pub fn check_battery_events(&mut self, from_broadcast: bool) {
        let b = query_battery();
        let prev = self.battery;
        self.battery = b;
        if b.no_battery {
            return;
        }
        let now = Instant::now();
        let t = self.tokens();

        if let Some(was_ac) = self.last_ac_online {
            if was_ac != b.ac_online {
                self.last_ac_online = Some(b.ac_online);
                if b.ac_online {
                    self.low_batt_warned = false;
                    self.crit_batt_warned = false;
                }
                if self.store.s.ev_charging {
                    if b.ac_online {
                        self.post_toast(ToastEvent {
                            key: "power".into(),
                            kind: "charging".into(),
                            priority: PRI_CHARGING,
                            queueable: false,
                            duration_ms: 3200,
                            glyph: "\u{E945}".into(),
                            accent: t.green.to_qml(),
                            title: "Charging".into(),
                            subtitle: String::new(),
                            body: String::new(),
                            app_name: String::new(),
                            value: (b.percent as f64) / 100.0,
                            value_text: format!("{}%", b.percent),
                            interactive_slider: String::new(),
                            icon_url: String::new(),
                            count: 1,
                            started_at: now,
                            remain_ms: 3200,
                            click_action: ToastAction::None,
                        });
                    } else {
                        let col = if b.percent <= self.store.s.low_battery {
                            t.red.to_qml()
                        } else {
                            t.hover.to_qml()
                        };
                        self.post_toast(ToastEvent {
                            key: "power".into(),
                            kind: "system".into(),
                            priority: PRI_CHARGING,
                            queueable: false,
                            duration_ms: 3000,
                            glyph: "\u{E83F}".into(),
                            accent: col,
                            title: "On battery".into(),
                            subtitle: format!("{}% left", b.percent),
                            body: String::new(),
                            app_name: String::new(),
                            value: 0.0,
                            value_text: String::new(),
                            interactive_slider: String::new(),
                            icon_url: String::new(),
                            count: 1,
                            started_at: now,
                            remain_ms: 3000,
                            click_action: ToastAction::None,
                        });
                    }
                }
            }
        } else {
            self.last_ac_online = Some(b.ac_online);
        }

        if !b.ac_online && self.store.s.ev_low_battery {
            if b.percent <= self.store.s.critical_battery && !self.crit_batt_warned {
                self.crit_batt_warned = true;
                self.post_toast(ToastEvent {
                    key: "battery".into(),
                    kind: "system".into(),
                    priority: PRI_URGENT,
                    queueable: true,
                    duration_ms: 0,
                    glyph: "\u{E850}".into(),
                    accent: t.red.to_qml(),
                    title: format!("Battery critical · {}%", b.percent),
                    subtitle: "Plug in your charger now".into(),
                    body: String::new(),
                    app_name: String::new(),
                    value: 0.0,
                    value_text: String::new(),
                    interactive_slider: String::new(),
                    icon_url: String::new(),
                    count: 1,
                    started_at: now,
                    remain_ms: 0,
                    click_action: ToastAction::None,
                });
            } else if b.percent <= self.store.s.low_battery && !self.low_batt_warned {
                self.low_batt_warned = true;
                let dur = self.store.s.system_ms.max(1500) as u64;
                self.post_toast(ToastEvent {
                    key: "battery".into(),
                    kind: "system".into(),
                    priority: PRI_SYSTEM,
                    queueable: true,
                    duration_ms: dur,
                    glyph: "\u{E851}".into(),
                    accent: t.orange.to_qml(),
                    title: format!("Battery low · {}%", b.percent),
                    subtitle: "Consider plugging in".into(),
                    body: String::new(),
                    app_name: String::new(),
                    value: 0.0,
                    value_text: String::new(),
                    interactive_slider: String::new(),
                    icon_url: String::new(),
                    count: 1,
                    started_at: now,
                    remain_ms: dur,
                    click_action: ToastAction::None,
                });
            }
        }

        if from_broadcast || prev.percent != b.percent || prev.ac_online != b.ac_online {
            self.push_island();
        }
    }

    pub fn restart_app(&mut self) {
        self.store.save_settings();
        self.store.save_todos();
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe)
                .args(["--silent", "--restart"])
                .spawn();
        }
        qt::quit_app();
    }
}

impl QtHandler for AppController {
    fn on_ready(&mut self) {
        crate::updater::cleanup_old();

        let host = WinMsgHost::create(self.sink.clone());
        let msg_hwnd = host.hwnd;
        self.msg_host = Some(host);

        self.audio = Some(AudioService::new(self.sink.clone()));
        self.brightness = Some(BrightnessService::new(self.sink.clone()));
        self.media_svc = Some(MediaService::new(self.sink.clone()));
        self.visualizer = Some(crate::services::visualizer::Visualizer::new());
        start_network_monitor(self.sink.clone());
        crate::services::privacy::start_privacy_monitor(self.sink.clone());
        self.bt_svc = Some(BluetoothService::new(self.sink.clone()));
        self.notify_svc = Some(NotifyService::new(self.sink.clone()));
        self.mouse_hook = Some(MouseOutsideHook::new(self.sink.clone()));
        self.topo_watcher = Some(WindowTopologyWatcher::new(self.sink.clone()));
        self.apps.reindex(self.sink.clone());
        self.ai = Some(AiService::new(self.sink.clone(), &self.store.s));

        let upd = Updater::new(self.sink.clone());
        if self.store.s.auto_check_updates {
            upd.check_async(true);
        }
        self.updater = Some(upd);

        if !msg_hwnd.0.is_null() {
            self.hotkeys.apply(msg_hwnd, &self.store.s.hotkeys);
            let mut wk = WinKeysManager::new(self.sink.clone());
            wk.apply(msg_hwnd, self.store.s.linux_win_keys);
            self.winkeys = Some(wk);
        }

        if !self.store.s.setup_done {
            self.wizard_open = true;
            self.wizard_step = 0;
        }

        // Caffeine was on when the app last ran: back on, quietly (no "Caffeine on" note at every
        // start). On this thread, like the toggle: Windows ties the request to the thread.
        if self.store.s.caffeine {
            self.caffeine = true;
            crate::services::power_sys::set_caffeine_execution_state(true);
        }

        self.push_all_slices();
    }

    fn on_tick(&mut self) {
        self.drain_events();
        let now = Instant::now();
        self.update_visualizer(now);

        // Startup greeting check after 600ms
        if !self.welcome_checked
            && now.saturating_duration_since(self.start_instant) >= Duration::from_millis(600)
        {
            self.welcome_checked = true;
            if !self.wizard_open {
                let boot_id = current_boot_id();
                let show_welcome = self.store.s.welcome
                    && (self.store.s.welcome_mode == 0
                        || self.store.s.last_welcome_boot != boot_id);
                if show_welcome {
                    self.store.s.last_welcome_boot = boot_id;
                    self.store.save_settings();
                    self.preview_welcome();
                } else if !self.silent_start {
                    let acc = self.tokens().accent.to_qml();
                    self.post_toast(ToastEvent {
                        key: "hello".into(),
                        kind: "system".into(),
                        priority: PRI_SYSTEM,
                        queueable: true,
                        duration_ms: 2600,
                        glyph: "\u{E945}".into(),
                        accent: acc,
                        title: "Dynamic Island is on".into(),
                        subtitle: "Click to open · right-click for menu".into(),
                        body: String::new(),
                        app_name: String::new(),
                        value: 0.0,
                        value_text: String::new(),
                        interactive_slider: String::new(),
                        icon_url: String::new(),
                        count: 1,
                        started_at: now,
                        remain_ms: 2600,
                        click_action: ToastAction::OpenPage("home"),
                    });
                }
            }
        }

        // Active toast expiration & pause-on-hover
        let mut expired = false;
        if let Some(ev) = &mut self.active_toast {
            if ev.duration_ms > 0 {
                if self.hovered && self.store.s.pause_on_hover {
                    let el = now.saturating_duration_since(ev.started_at).as_millis() as u64;
                    ev.remain_ms = ev.remain_ms.saturating_sub(el).max(900);
                    ev.started_at = now;
                } else {
                    let el = now.saturating_duration_since(ev.started_at).as_millis() as u64;
                    if el >= ev.remain_ms {
                        expired = true;
                    }
                }
            }
        }
        if expired {
            self.dismiss_toast();
        } else if self
            .active_toast
            .as_ref()
            .map(|e| e.kind == "notify")
            .unwrap_or(false)
        {
            self.push_active_event();
        }

        if self.settings_save_due.map(|d| now >= d).unwrap_or(false) {
            self.settings_save_due = None;
            self.store.save_settings();
        }

        // Party end check
        if let Some(until) = self.party_until {
            if now >= until {
                self.party_until = None;
                self.push_island();
            }
        }

        // Mini tab approach peek & dwell reveal
        if self.want_mini() && !self.island_hwnd.0.is_null() {
            let hold_peek = self
                .mini_peek_hold_until
                .map(|u| now < u)
                .unwrap_or(false);
            unsafe {
                let mut pt = windows::Win32::Foundation::POINT::default();
                if GetCursorPos(&mut pt).is_ok() {
                    let (mon, _) = primary_monitor_rects();
                    let dpr = (GetDpiForWindow(self.island_hwnd) as f64 / 96.0).max(1.0);
                    let sc = self.store.s.scale.clamp(0.6, 1.6);
                    let cx = (mon.left + mon.right) / 2
                        + ((self.store.s.offset_x as f64) * dpr).round() as i32;
                    let dx = (pt.x - cx).abs() as f64;
                    let dy = (pt.y - mon.top).max(0) as f64;
                    let near = hold_peek || (dx < 150.0 * sc * dpr && dy < 44.0 * dpr);
                    let over_tab = dx < (if self.mini_peek { 72.0 } else { 60.0 }) * sc * dpr
                        && dy < (if self.mini_peek { 14.0 } else { 10.0 }) * dpr;

                    let mut changed = false;
                    if near != self.mini_peek {
                        self.mini_peek = near;
                        changed = true;
                    }
                    if over_tab {
                        let since = *self.mini_dwell_since.get_or_insert(now);
                        if !self.mini_reveal
                            && now.saturating_duration_since(since) >= Duration::from_millis(160)
                        {
                            self.mini_reveal = true;
                            changed = true;
                        }
                    } else {
                        self.mini_dwell_since = None;
                        if self.mini_reveal && !near && !self.hovered {
                            self.mini_reveal = false;
                            changed = true;
                        }
                    }
                    if changed {
                        self.push_island();
                    }
                }
            }
        } else if self.mini_peek || self.mini_reveal {
            self.mini_peek = false;
            self.mini_reveal = false;
        }

        self.maybe_fetch_weather(now);
        self.maybe_fetch_lyrics(now);
        self.update_pill_lyric(now);

        // Countdown Timer
        if self.timer.running && !self.timer.paused {
            let dt = now
                .saturating_duration_since(self.timer.last_tick)
                .as_secs_f64();
            self.timer.last_tick = now;
            self.timer.rem_secs -= dt;
            if self.timer.rem_secs <= 0.0 && self.timer.focus.is_some() {
                // a Focus phase ended: the session moves on by itself
                self.advance_focus(false);
            } else if self.timer.rem_secs <= 0.0 {
                self.timer.running = false;
                self.timer.rem_secs = 0.0;
                if self.store.s.timer_sound {
                    play_alarm_sound();
                }
                qt::emit_shake();
                let orange = self.tokens().orange.to_qml();
                self.post_toast(ToastEvent {
                    key: "timer-done".into(),
                    kind: "system".into(),
                    priority: PRI_URGENT,
                    queueable: true,
                    duration_ms: 0,
                    glyph: "\u{E916}".into(),
                    accent: orange,
                    title: "Time's up!".into(),
                    subtitle: format!(
                        "{} timer finished · click to dismiss",
                        fmt_seconds(self.timer.total_secs)
                    ),
                    body: String::new(),
                    app_name: String::new(),
                    value: 0.0,
                    value_text: String::new(),
                    interactive_slider: String::new(),
                    icon_url: String::new(),
                    count: 1,
                    started_at: now,
                    remain_ms: 0,
                    click_action: ToastAction::StopAlarm,
                });
                self.push_timer();
                self.push_island();
            } else {
                // Push when the shown second changes, and at most ~4×/s for the ring (which eases
                // between updates on its own); every 50 ms tick was 20 full pushes a second.
                let sec = self.timer.rem_secs.ceil() as i64;
                if sec != self.timer_shown_sec
                    || now.saturating_duration_since(self.timer_pushed_at) >= Duration::from_millis(250)
                {
                    self.timer_shown_sec = sec;
                    self.timer_pushed_at = now;
                    self.push_timer();
                    if !self.expanded || self.current_page == "home" {
                        self.push_island();
                    }
                }
            }
        } else {
            self.timer.last_tick = now;
        }

        // Media timeline interpolation while Media or Home page is visible
        if self.media.playing && self.expanded {
            if self.current_page == "media" {
                self.push_media();
            } else if self.current_page == "home"
                && now.saturating_duration_since(self.last_home_media_push) >= Duration::from_millis(250)
            {
                self.last_home_media_push = now;
                self.push_island();
            }
        }

        // Games tick
        if self.expanded && self.current_page == "games" {
            let prev_best_b = self.store.s.game_best.get("blocks").copied().unwrap_or(0);
            if self.games.tick(now, &mut self.store.s) {
                if self.store.s.game_best.get("blocks").copied().unwrap_or(0) != prev_best_b {
                    self.store.save_settings();
                }
                self.push_games();
            } else if matches!(
                self.games.active_game.as_deref(),
                Some("sudoku") | Some("mines")
            ) {
                self.push_games();
            }
        }
        // Tick fast only while something time-sensitive is on screen; a quiet closed island ticks at
        // 5 Hz (service events still wake the controller immediately).
        let want_tick = if self.expanded && self.current_page == "games" && self.games.needs_fast_tick() {
            16
        } else if self.expanded
            || !self.overlay.is_empty()
            || self.active_toast.is_some()
            || self.want_mini()
            || self.mini_peek
            || self.mini_reveal
            || self.hovered
            || self.party_until.is_some()
            || self.drag_files_active
        {
            50
        } else if self.lyrics_on_pill(now) {
            // the pill follows the singing: a line change lands within 0.1 s
            100
        } else {
            200
        };
        if want_tick != self.tick_ms {
            self.tick_ms = want_tick;
            qt::set_tick_ms(want_tick);
        }

        // A pause's grace is over: hand the pill back (otherwise it would wait for the next minute
        // push of the clock to notice)
        if let Some(at) = self.media_paused_at {
            if now.saturating_duration_since(at) >= MEDIA_PAUSE_GRACE {
                self.media_paused_at = None;
                self.push_island();
            }
        }

        // Clock string check (1s granularity)
        let clk_key = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        if clk_key != self.last_clock_str {
            let prev_min = self.last_clock_str.get(..16).unwrap_or("").to_string();
            let cur_min = clk_key.get(..16).unwrap_or("").to_string();
            self.last_clock_str = clk_key;
            if self.store.s.clock_seconds || prev_min != cur_min {
                self.push_island();
            }
        }

        // System stats every 1500ms. While the System page is open: full refresh + push. Otherwise
        // only the cheap counters, so the 60 s CPU chart is already populated when the page opens.
        if now.saturating_duration_since(self.last_stats_at) >= Duration::from_millis(1500) {
            self.last_stats_at = now;
            if self.expanded && self.current_page == "system" {
                self.refresh_stats();
            } else {
                self.sys_stats.sample_sync();
            }
        }

        // Battery poll every 25s
        if now.saturating_duration_since(self.last_batt_at) >= Duration::from_secs(25) {
            self.last_batt_at = now;
            self.check_battery_events(false);
        }

        // Fullscreen / overlap fallback poll every 3s
        if now.saturating_duration_since(self.last_fs_at) >= Duration::from_secs(3) {
            self.last_fs_at = now;
            self.update_topology();
        }
    }

    fn on_action(&mut self, action: &str, payload: Value) {
        self.dispatch_qml_action(action, payload);
    }

    fn on_island_hwnd(&mut self, hwnd: HWND) {
        self.island_hwnd = hwnd;
        self.update_topology();
    }

    fn on_aux_hwnd(&mut self, kind: &str, hwnd: HWND) {
        if hwnd.0.is_null() {
            self.aux_hwnds.remove(kind);
        } else {
            self.aux_hwnds.insert(kind.to_string(), hwnd);
        }
    }
}

fn middle_trim(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars || max_chars < 5 {
        return s.to_string();
    }
    let head = (max_chars - 1) / 2;
    let tail = max_chars - 1 - head;
    let mut out: String = chars[..head].iter().collect();
    out.push('…');
    out.extend(chars[chars.len() - tail..].iter());
    out
}

fn current_boot_id() -> String {
    let up_secs = unsafe { GetTickCount64() / 1000 };
    let boot_epoch = (Local::now().timestamp() - up_secs as i64) / 60;
    boot_epoch.to_string()
}

fn play_alarm_sound() {
    let wav = r"C:\Windows\Media\Alarm01.wav";
    if Path::new(wav).is_file() {
        let wide = to_wide_str(wav);
        unsafe {
            let _ = PlaySoundW(
                PCWSTR(wide.as_ptr()),
                None,
                SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
            );
        }
    }
}

/// A short, soft cue for a Focus phase change (the alarm is for a finished timer).
fn play_chime_sound() {
    for wav in [
        r"C:WindowsMediaWindows Notify Calendar.wav",
        r"C:WindowsMediaimes.wav",
    ] {
        if Path::new(wav).is_file() {
            let wide = to_wide_str(wav);
            unsafe {
                let _ = PlaySoundW(
                    PCWSTR(wide.as_ptr()),
                    None,
                    SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
                );
            }
            return;
        }
    }
}

/// "25 min", "1 h", "1 h 30 min"
fn fmt_minutes(m: i32) -> String {
    let m = m.max(0);
    match (m / 60, m % 60) {
        (0, r) => format!("{} min", r),
        (h, 0) => format!("{} h", h),
        (h, r) => format!("{} h {} min", h, r),
    }
}

fn stop_alarm_sound() {
    unsafe {
        let _ = PlaySoundW(PCWSTR::null(), None, SND_ASYNC);
    }
}

fn read_clipboard_summary() -> Option<String> {
    unsafe {
        if IsClipboardFormatAvailable(15).is_ok() {
            return Some("Files copied".to_string());
        }
        if IsClipboardFormatAvailable(2).is_ok() || IsClipboardFormatAvailable(8).is_ok() {
            return Some("Image".to_string());
        }
        if IsClipboardFormatAvailable(13).is_err() {
            return None;
        }
        if OpenClipboard(HWND::default()).is_err() {
            return None;
        }
        let mut res = None;
        if let Ok(h) = GetClipboardData(13) {
            let ptr = GlobalLock(windows::Win32::Foundation::HGLOBAL(h.0)) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while len < 512 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let raw = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(h.0));
                let single: String = raw
                    .replace('\r', " ")
                    .replace('\n', " ")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                if !single.is_empty() {
                    if single.chars().count() > 48 {
                        res = Some(single.chars().take(48).collect::<String>() + "…");
                    } else {
                        res = Some(single);
                    }
                }
            }
        }
        let _ = CloseClipboard();
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The same countdown described at different moments (as ticks leave it) must end at the same
    // wall-clock time, sub-second phase included: the "Ends" minute must not flicker.
    #[test]
    fn timer_ends_at_is_the_same_whenever_it_is_asked() {
        let end = Instant::now() + Duration::from_secs(1500);
        let mut t = TimerState::new(25);
        t.running = true;
        let mut ends = Vec::new();
        for ms_into_countdown in [0u64, 137, 700, 999, 1_000, 61_250, 899_999] {
            let rem = Duration::from_millis(1_500_000 - ms_into_countdown);
            t.last_tick = end - rem;
            t.rem_secs = rem.as_secs_f64();
            ends.push(t.ends_at());
        }
        for e in &ends {
            let off = (*e - ends[0]).num_milliseconds().abs();
            assert!(off < 25, "end moved by {off} ms");
        }
    }

    fn walk(rounds: i32, long_break: bool) -> Vec<(FocusPhase, i32)> {
        let mut s = FocusSession { phase: FocusPhase::Focus, round: 1, rounds };
        let mut seen = vec![(s.phase, s.round)];
        while let Some(n) = s.next(long_break) {
            seen.push((n.phase, n.round));
            s = n;
        }
        seen
    }

    #[test]
    fn focus_session_alternates_and_ends_with_a_long_break() {
        use FocusPhase::*;
        assert_eq!(
            walk(3, true),
            vec![(Focus, 1), (Break, 1), (Focus, 2), (Break, 2), (Focus, 3), (LongBreak, 3)]
        );
        // no long break: the last focus ends the session
        assert_eq!(walk(2, false), vec![(Focus, 1), (Break, 1), (Focus, 2)]);
        // a single round never gets a short break
        assert_eq!(walk(1, true), vec![(Focus, 1), (LongBreak, 1)]);
    }
}
