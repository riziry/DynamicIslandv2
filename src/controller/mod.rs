//! The app's brain: `AppController` owns the settings, the services and every piece of state the
//! QML windows show, and publishes that state as "slices" (`qt::set_slice`).
//!
//! The controller is split by feature; each file adds its own `impl AppController` block:
//!
//! | file                 | what's in it                                                       |
//! |----------------------|--------------------------------------------------------------------|
//! | mod.rs               | the `AppController` struct, `new()`, shared constants and helpers  |
//! | tick.rs              | Qt hooks: `on_ready`, the adaptive `on_tick`, `on_action`          |
//! | events/              | background `AppEvent`s from the services, one file per domain      |
//! | actions/             | QML actions (`Backend.dispatch`) and `--ipc`, one file per page    |
//! | shell.rs             | expand / collapse, overlays, welcome, party, topology              |
//! | island.rs            | the Island slice (closed pill, open island) and the active event   |
//! | toast.rs             | toast events, priorities and the queue                             |
//! | osd.rs               | volume / brightness OSDs, battery events                           |
//! | theme.rs             | the Theme slice                                                    |
//! | settings.rs          | the Settings and Windows slices                                    |
//! | config_sync.rs       | the user's config file (dynamicisland.conf): load, hot reload      |
//! | media.rs / lyrics.rs | the playing song and its lyrics                                    |
//! | timer.rs             | countdowns and Focus sessions                                      |
//! | weather.rs           | Home's weather                                                     |
//! | pages.rs             | To-do, Shelf, System stats, Games slices                           |
//! | ai.rs / launcher.rs / wallpaper.rs | those pages' slices                                  |
//! | util.rs              | sounds, formatting and other small helpers                         |

pub mod actions;
mod ai;
mod config_sync;
#[cfg(test)]
mod sim_dump;
mod events;
mod island;
mod launcher;
mod lyrics;
mod media;
mod osd;
mod pages;
mod settings;
mod shell;
mod theme;
mod tick;
mod timer;
mod toast;
mod util;
mod wallpaper;
mod weather;

pub use timer::{FocusPhase, FocusSession, TimerState};
pub use toast::{ToastAction, ToastEvent};
pub(crate) use util::*;
pub use wallpaper::WallpaperState;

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
    /// The "config file has a mistake" note was shown (a clean reload takes it away).
    pub config_problem_shown: bool,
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
            config_problem_shown: false,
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
