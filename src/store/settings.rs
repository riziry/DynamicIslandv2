//! `AppSettings`: every setting with its settings.json name, the defaults, the default hotkeys, and `normalize` / `set_by_name`.

use super::*;


pub const DEFAULT_PROMPT: &str = "You are an assistant inside Flux Island, an island at the top of the user's Windows screen. Answer concisely. Use Markdown only when it helps (code blocks, short lists). Reply in the user's language.";
/// Defaults of earlier versions: a saved prompt that is still one of these gets today's default.
const OLD_DEFAULT_PROMPTS: &[&str] = &[
    "You are an assistant inside a Windows Dynamic Island. Answer concisely. Use Markdown only when it helps (code blocks, short lists). Reply in the user's language.",
];

pub(super) fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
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
    /// The motion tiers' base lengths in ms (QML `Motion.fast` …), before the speed setting.
    #[serde(rename = "MotionFastMs")]
    pub motion_fast_ms: i32,
    #[serde(rename = "MotionNormalMs")]
    pub motion_normal_ms: i32,
    #[serde(rename = "MotionSlowMs")]
    pub motion_slow_ms: i32,
    #[serde(rename = "MotionEmphasisMs")]
    pub motion_emphasis_ms: i32,
    /// How the open island goes from page to page: 0 slide · 1 fade.
    #[serde(rename = "PageTransition")]
    pub page_transition: i32,
    /// Animation moments switched or tuned on their own (Settings → Mouse & animation, or the
    /// config file's `animations`): name → `on|off, pace, curve, style` (see `crate::motion`).
    #[serde(rename = "Animations", deserialize_with = "null_default")]
    pub animations: std::collections::BTreeMap<String, String>,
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
    /// While music has the closed pill, a running timer sits in a bubble on its left (off: the
    /// timer takes the pill)
    #[serde(rename = "TimerBubble")]
    pub timer_bubble: bool,
    /// The music pill shows the song and artist between the artwork and the bars (when no lyric
    /// line is there)
    #[serde(rename = "PillTrackInfo")]
    pub pill_track_info: bool,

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
    /// The launcher finds files and folders by name (its own index of the folders below).
    #[serde(rename = "FileSearch")]
    pub file_search: bool,
    /// Folders the launcher's file search walks; empty = Desktop, Documents, Downloads, Pictures,
    /// Music, Videos and OneDrive.
    #[serde(rename = "FileSearchFolders", deserialize_with = "null_default")]
    pub file_search_folders: Vec<String>,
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

    /// Palette colors replaced by the config file's `theme { … }` ("accent" → "#rrggbb"). Only the
    /// config file sets these, so they aren't kept in settings.json.
    #[serde(skip)]
    pub color_overrides: HashMap<String, String>,
    /// Your own commands (name → what to run), from the config file's `commands` section: the
    /// launcher finds them by name, Home can have them as tiles, `hotkeys` can bind them. Like the
    /// colors, only the config file sets them.
    #[serde(skip)]
    pub commands: std::collections::BTreeMap<String, String>,
    /// Shortcuts for those commands (name → keys), from the config file's `hotkeys` section.
    #[serde(skip)]
    pub command_hotkeys: std::collections::BTreeMap<String, String>,
    /// Your own easing curves (name → cubic Bézier x1, y1, x2, y2), from the config file's
    /// `curves` section, for `animations` lines to use. Only the config file sets them.
    #[serde(skip)]
    pub curves: std::collections::BTreeMap<String, [f64; 4]>,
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
            motion_fast_ms: 140,
            motion_normal_ms: 220,
            motion_slow_ms: 340,
            motion_emphasis_ms: 520,
            page_transition: 0,
            animations: Default::default(),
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
            timer_bubble: true,
            pill_track_info: true,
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
            file_search: true,
            file_search_folders: Vec::new(),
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
            color_overrides: HashMap::new(),
            commands: Default::default(),
            command_hotkeys: Default::default(),
            curves: Default::default(),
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
        self.motion_fast_ms = self.motion_fast_ms.clamp(20, 1000);
        self.motion_normal_ms = self.motion_normal_ms.clamp(40, 1500);
        self.motion_slow_ms = self.motion_slow_ms.clamp(60, 2000);
        self.motion_emphasis_ms = self.motion_emphasis_ms.clamp(80, 3000);
        self.page_transition = self.page_transition.clamp(0, 1);
        crate::motion::normalize(&mut self.animations);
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
            || OLD_DEFAULT_PROMPTS.contains(&self.system_prompt.as_str())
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
            // a list: comma-separated ("games, ai")
            Some(serde_json::Value::Array(_)) => serde_json::Value::Array(
                raw_val
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| serde_json::Value::String(s.to_string()))
                    .collect(),
            ),
            _ => return false,
        };
        obj.insert(key, new_json_val);
        if let Ok(mut updated) = serde_json::from_value::<AppSettings>(val) {
            // what only the config file sets isn't in the JSON: carried over
            updated.color_overrides = std::mem::take(&mut self.color_overrides);
            updated.commands = std::mem::take(&mut self.commands);
            updated.command_hotkeys = std::mem::take(&mut self.command_hotkeys);
            updated.curves = std::mem::take(&mut self.curves);
            updated.normalize();
            *self = updated;
            true
        } else {
            false
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_by_name_takes_comma_separated_lists() {
        let mut s = AppSettings::default();
        assert!(s.set_by_name("FileSearchFolders", r"D:\Projects, E:\Photos ,"));
        assert_eq!(s.file_search_folders, vec![r"D:\Projects".to_string(), r"E:\Photos".to_string()]);
        // empty clears it
        assert!(s.set_by_name("filesearchfolders", " "));
        assert!(s.file_search_folders.is_empty());
        assert!(s.set_by_name("FileSearch", "false"));
        assert!(!s.file_search);
    }
}
