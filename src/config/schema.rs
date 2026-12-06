//! Every setting the config file knows: its section, its name there, the `AppSettings` field it
//! sets (by its JSON name in settings.json), its type and a one-line description.
//!
//! To expose a new setting in the config file, add a row here: loading, hot reload, writing back
//! from the Settings window and the generated file's comments all come from this table.

/// How a value is read from and written to the config file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Bool,
    Int,
    Float,
    Str,
    /// A number the Settings window shows as a choice; the file uses these names (index = value).
    Enum(&'static [&'static str]),
    /// A list of strings, written comma-separated.
    List,
}

pub struct Key {
    pub section: &'static str,
    pub name: &'static str,
    /// The field's name in settings.json (`AppSettings` serde name).
    pub field: &'static str,
    pub kind: Kind,
    pub doc: &'static str,
}

impl Key {
    pub fn path(&self) -> String {
        format!("{}:{}", self.section, self.name)
    }
}

/// Sections in the order the generated file lists them, with a comment for each.
pub const SECTIONS: &[(&str, &str)] = &[
    ("general", "Who you are and how the island greets you"),
    ("island", "Where the island sits, how big it is and when it shows"),
    ("appearance", "Shape, colors and type"),
    ("animation", "Motion as a whole: the speed and the lengths everything is built from"),
    ("animations", "Each moment the island animates, on its own, like Hyprland: name = on|off, pace, curve, style. A value left out comes from the moment above it (global > island > bump …)"),
    ("curves", "Your own easing curves for `animations`: name = x1, y1, x2, y2 (a cubic Bézier, like Hyprland's bezier or CSS cubic-bezier)"),
    ("clock", "The clock on the idle island"),
    ("media", "Music on the island"),
    ("events", "What the island tells you about (true = show it) and for how long"),
    ("notifications", "App notifications"),
    ("timer", "Timer page and Focus sessions"),
    ("weather", "Weather on Home (Open-Meteo; empty city = off, nothing is fetched)"),
    ("pages", "Which pages the island has, in what order"),
    ("shelf", "Shelf page and clipboard history"),
    ("todo", "To-do page"),
    ("ai", "AI chat"),
    ("launcher", "The launcher (Alt+Space)"),
    ("wallpaper", "Wallpaper picker"),
    ("winkeys", "Linux-style Win-key shortcuts"),
    ("commands", "Your own commands: name = what to run. Type the name in the launcher, pick it as a Home tile, give it a shortcut in `hotkeys` or run it with `--ipc run name`"),
    ("hotkeys", "Global shortcuts: action = keys (e.g. Ctrl+Alt+I). Empty = no shortcut. One of your commands can be an action too"),
    ("theme", "Override single colors of the palette (#rrggbb, rgb(rrggbb), rgba(rrggbbaa))"),
];

use Kind::*;

macro_rules! k {
    ($sec:literal, $name:literal, $field:literal, $kind:expr, $doc:literal) => {
        Key { section: $sec, name: $name, field: $field, kind: $kind, doc: $doc }
    };
}

pub const KEYS: &[Key] = &[
    // general
    k!("general", "name", "UserName", Str, "Your name, for the greeting"),
    k!("general", "welcome", "Welcome", Bool, "Greet you when the island starts"),
    k!("general", "welcome_mode", "WelcomeMode", Enum(&["every_start", "once_per_boot"]), "When to greet: every_start | once_per_boot (the first start after the PC starts)"),
    k!("general", "greeting", "GreetingText", Str, "Custom greeting (empty = the usual one)"),
    k!("general", "search_engine", "SearchEngine", Str, "Launcher web search: google | bing | duckduckgo"),
    k!("general", "auto_check_updates", "AutoCheckUpdates", Bool, "Look for new versions on GitHub"),
    // island
    k!("island", "size", "Size", Enum(&["compact", "default", "large"]), "Size preset: compact | default | large"),
    k!("island", "scale", "Scale", Float, "Extra scale on top of the preset (1.0 = as is)"),
    k!("island", "expanded_width", "ExpandedWidth", Int, "Width of the open island, in px"),
    k!("island", "offset_x", "OffsetX", Int, "Move the island sideways, in px"),
    k!("island", "offset_y", "OffsetY", Int, "Move the island down, in px"),
    k!("island", "visibility", "Visibility", Enum(&["always", "smart", "auto_hide"]), "always | smart | auto_hide"),
    k!("island", "show_when_idle", "ShowWhenIdle", Bool, "Keep the island on screen when nothing is happening"),
    k!("island", "fullscreen_tab", "FullscreenNotch", Bool, "Over fullscreen apps: true = a small tab, false = hidden"),
    k!("island", "fullscreen_quiet", "FullscreenQuiet", Bool, "Over fullscreen apps, song changes ping the tab instead of opening"),
    k!("island", "open_on_hover", "HoverExpand", Bool, "Rest the pointer on the island to open it (false: click to open)"),
    k!("island", "hover_delay", "HoverDelay", Int, "Milliseconds to rest the pointer before it opens"),
    k!("island", "pause_on_hover", "PauseOnHover", Bool, "Events stay while the pointer is over the island"),
    k!("island", "scroll_volume", "ScrollVolume", Bool, "Mouse wheel over the island changes the volume"),
    k!("island", "reverse_swipe", "InvertSwipe", Bool, "Flip which way a two-finger swipe turns the pages"),
    k!("island", "loop_pages", "LoopPages", Bool, "Swiping past the last page goes back to the first"),
    // appearance
    k!("appearance", "palette", "Palette", Str, "oled | graphite | tokyonight | catppuccin | nord | gruvbox | rosepine | aurora | sunset | forest | wallpaper | custom"),
    k!("appearance", "custom_accent", "CustomAccent", Str, "palette = custom: accent color"),
    k!("appearance", "custom_accent2", "CustomAccent2", Str, "palette = custom: second accent (a different one = gradient)"),
    k!("appearance", "tint_hue", "TintHue", Float, "palette = custom: background hue, 0..1"),
    k!("appearance", "tint_strength", "TintStrength", Float, "palette = custom: background saturation, 0..1"),
    k!("appearance", "depth", "Depth", Float, "palette = custom: background lightness, 0..1"),
    k!("appearance", "style", "Style", Enum(&["pill", "notch"]), "pill | notch"),
    k!("appearance", "corners", "Shape", Enum(&["capsule", "rounded", "square"]), "capsule | rounded | square"),
    k!("appearance", "background", "Tint", Enum(&["dark", "card", "accent", "gradient"]), "The island's background: dark | card | accent | gradient"),
    k!("appearance", "border", "Outline", Enum(&["none", "subtle", "accent", "gradient"]), "none | subtle | accent | gradient"),
    k!("appearance", "border_width", "OutlineWidth", Float, "Border thickness, in px (0.5 .. 3)"),
    k!("appearance", "shadows", "Shadows", Bool, "Soft shadows under the island and cards"),
    k!("appearance", "font", "Font", Enum(&["inter", "segoe_ui", "custom", "jetbrains"]), "inter | segoe_ui | custom | jetbrains"),
    k!("appearance", "font_custom", "FontCustom", Str, "font = custom: the font family's name"),
    k!("appearance", "renderer", "Renderer", Enum(&["gpu", "compatible"]), "gpu | compatible (takes effect after a restart)"),
    // animation
    k!("animation", "speed", "AnimMode", Enum(&["off", "fast", "normal", "slow", "custom"]), "off | fast | normal | slow | custom"),
    k!("animation", "custom_pace", "AnimCustom", Float, "speed = custom: below 1.0 is faster, above is slower"),
    k!("animation", "springy", "Springy", Bool, "Soft overshoot when the island changes shape and things pop in (the `island` moment's usual style: bouncy | smooth)"),
    k!("animation", "content_motion", "ContentMotion", Bool, "Text rolls and beats cascade as content changes (the `content` moment in `animations`)"),
    k!("animation", "page_transition", "PageTransition", Enum(&["slide", "fade"]), "Going from page to page: slide (sideways) | fade (in place) (the `pages` moment's usual style)"),
    k!("animation", "fast_ms", "MotionFastMs", Int, "Length of quick changes (hover, highlights), ms at normal speed"),
    k!("animation", "normal_ms", "MotionNormalMs", Int, "Length of most changes (a panel showing, a value moving), ms"),
    k!("animation", "slow_ms", "MotionSlowMs", Int, "Length of bigger moves and layout changes, ms"),
    k!("animation", "emphasis_ms", "MotionEmphasisMs", Int, "Length of the big moments (the island, a page arriving), ms"),
    // clock
    k!("clock", "enabled", "IdleClock", Bool, "Show the clock on the idle island"),
    k!("clock", "24h", "Clock24h", Bool, "24-hour clock"),
    k!("clock", "seconds", "ClockSeconds", Bool, "Show seconds"),
    k!("clock", "date", "IdleDate", Bool, "Show the date"),
    k!("clock", "bubble", "ClockBubble", Bool, "While music or a timer has the island, keep the clock in a bubble beside it"),
    // media
    k!("media", "bars", "Waveform", Enum(&["full", "light", "off"]), "Sound bars while music plays: full | light | off"),
    k!("media", "glow", "ExtraMotion", Bool, "The island glows in the colors of the album art"),
    k!("media", "ambient", "AmbientMedia", Bool, "Blurred artwork behind the Media page"),
    k!("media", "lyrics", "Lyrics", Bool, "Synced lyrics from LRCLIB (sends title, artist, length)"),
    k!("media", "lyrics_on_pill", "LyricsOnPill", Bool, "Show the line being sung on the closed island"),
    k!("media", "pill_track_info", "PillTrackInfo", Bool, "Show the song and artist on the closed island while music plays (when no lyric line is there)"),
    k!("media", "lyrics_delay", "LyricsDelay", Float, "Seconds to shift every song's lyrics (+ = later), -5..5"),
    // events
    k!("events", "volume", "EvVolume", Bool, "Volume changes"),
    k!("events", "brightness", "EvBrightness", Bool, "Brightness changes"),
    k!("events", "charging", "EvCharging", Bool, "Charger plugged in / out"),
    k!("events", "low_battery", "EvLowBattery", Bool, "Low battery"),
    k!("events", "network", "EvNetwork", Bool, "Network connected / lost"),
    k!("events", "bluetooth", "EvBluetooth", Bool, "Bluetooth devices"),
    k!("events", "display", "EvDisplay", Bool, "Displays added / removed"),
    k!("events", "mic", "EvMic", Bool, "Microphone muted / unmuted"),
    k!("events", "track", "EvTrack", Bool, "Song changes"),
    k!("events", "privacy", "EvPrivacy", Bool, "A note when an app starts using the camera or microphone"),
    k!("events", "privacy_dots", "PrivacyDots", Bool, "Green / orange dot while an app uses the camera / microphone"),
    k!("events", "clipboard", "EvClipboard", Bool, "Something was copied"),
    k!("events", "osd_ms", "OsdMs", Int, "How long volume / brightness show, in ms"),
    k!("events", "system_ms", "SystemMs", Int, "How long system events show, in ms"),
    k!("events", "track_ms", "TrackMs", Int, "How long a new song shows, in ms"),
    k!("events", "low_battery_level", "LowBattery", Int, "Battery % that counts as low"),
    k!("events", "critical_battery_level", "CriticalBattery", Int, "Battery % that counts as critical"),
    // notifications
    k!("notifications", "enabled", "EvApps", Bool, "Show app notifications on the island"),
    k!("notifications", "do_not_disturb", "DoNotDisturb", Bool, "Do Not Disturb (Windows' own, too)"),
    k!("notifications", "show_text", "NotifyShowText", Bool, "Show the message text"),
    k!("notifications", "duration_ms", "AppNotifyMs", Int, "How long a notification shows, in ms"),
    k!("notifications", "muted", "NotifyMuted", List, "Apps whose notifications never show, comma-separated"),
    // timer
    k!("timer", "presets", "TimerPresets", Str, "Preset minutes on the Timer page, comma-separated"),
    k!("timer", "sound", "TimerSound", Bool, "Ring when a countdown ends"),
    k!("timer", "bubble", "TimerBubble", Bool, "While music plays, a running timer sits in a bubble beside it (false: the timer takes the island)"),
    k!("timer", "focus_mode", "TimerFocusMode", Bool, "The Timer page shows Focus sessions instead of a countdown"),
    k!("timer", "focus_mins", "FocusMins", Int, "Focus length, minutes (1..180)"),
    k!("timer", "break_mins", "BreakMins", Int, "Break length, minutes (1..60)"),
    k!("timer", "long_break_mins", "LongBreakMins", Int, "Long break after the last round, minutes (0 = none)"),
    k!("timer", "rounds", "FocusRounds", Int, "Focus rounds per session (1..12)"),
    k!("timer", "auto_next", "FocusAutoNext", Bool, "Start the next phase on its own"),
    // weather
    k!("weather", "city", "WeatherCity", Str, "City name (empty = weather off)"),
    k!("weather", "fahrenheit", "WeatherFahrenheit", Bool, "°F instead of °C"),
    // pages
    k!("pages", "open_on", "OpenTo", Enum(&["smart", "home", "last_page"]), "Page the island opens on: smart (what's going on) | home | last_page"),
    k!("pages", "order", "PageOrder", List, "Page order: home, media, ai, timer, todo, shelf, system, games"),
    k!("pages", "hidden", "HiddenPages", List, "Pages to leave out"),
    k!("pages", "home_tiles", "HomeTiles", List, "Shortcut tiles on Home: search, caffeine, walls, timer, settings, ai, todo, shelf, system, games, media, or one of your commands"),
    // shelf
    k!("shelf", "max", "ShelfMax", Int, "Most files the Shelf keeps"),
    k!("shelf", "drag_mode", "ShelfDragMode", Str, "Dragging a file out of the Shelf: copy | move"),
    k!("shelf", "keep_after_drag", "ShelfKeepAfterDrag", Bool, "Keep a file on the Shelf after dragging it out"),
    k!("shelf", "clip_history", "ClipHistory", Bool, "Remember copied text (in memory only)"),
    // todo
    k!("todo", "max", "TodoMax", Int, "Most to-dos the list keeps"),
    // ai
    k!("ai", "provider", "AiProvider", Str, "claude | gemini | gpt"),
    k!("ai", "method", "AiMethod", Str, "auto | key (API key) | cli (the provider's command-line tool)"),
    k!("ai", "effort", "Effort", Str, "low | medium | high"),
    k!("ai", "system_prompt", "SystemPrompt", Str, "What the assistant is told before every chat"),
    // launcher
    k!("launcher", "files", "FileSearch", Bool, "Find files and folders by name (an index of the folders below, kept on this PC)"),
    k!("launcher", "file_folders", "FileSearchFolders", List, "Folders to search (empty = Desktop, Documents, Downloads, Pictures, Music, Videos, OneDrive)"),
    // wallpaper
    k!("wallpaper", "dir", "WallpaperDir", Str, "Folder of local wallpapers (empty = Pictures\\Wallpapers, or Pictures)"),
    k!("wallpaper", "fit", "WallpaperFit", Enum(&["fill", "fit", "center", "span"]), "fill | fit | center | span"),
    k!("wallpaper", "online_provider", "OnlineProvider", Str, "wallhaven | konachan | picsum | bing"),
    k!("wallpaper", "online_sort", "OnlineSort", Int, "Sort order of the online provider (its index in the picker)"),
    k!("wallpaper", "min_resolution", "WallhavenAtleast", Str, "Wallhaven: smallest resolution, e.g. 1920x1080"),
    k!("wallpaper", "categories", "WallhavenCategories", Str, "Wallhaven: general / anime / people as three 0|1 digits, e.g. 111"),
    k!("wallpaper", "blur_nsfw", "WallhavenBlurNsfw", Bool, "Blur NSFW thumbnails"),
    // winkeys
    k!("winkeys", "enabled", "LinuxWinKeys", Bool, "Win+Enter terminal, Win+F files, Win+B browser, Win+Q close window"),
    k!("winkeys", "terminal", "WinTerminal", Str, "Command for Win+Enter"),
    k!("winkeys", "files", "WinFiles", Str, "Command for Win+F"),
    k!("winkeys", "browser", "WinBrowser", Str, "Command for Win+B (empty = default browser)"),
    k!("winkeys", "move_follow", "WinMoveFollow", Bool, "Moving a window to another desktop follows it"),
];

/// Colors `theme { … }` can override (the palette's own colors; everything else derives from them).
pub const THEME_COLORS: &[(&str, &str)] = &[
    ("island", "The island's background"),
    ("surface", "Pages and cards"),
    ("raised", "Raised cards and buttons"),
    ("hover", "Hovered buttons"),
    ("text", "Text"),
    ("accent", "Accent"),
    ("accent2", "Second accent (gradients)"),
    ("green", "Good / on"),
    ("orange", "Warning / microphone dot"),
    ("red", "Errors / recording"),
    ("yellow", "Highlights"),
];

pub fn find(section: &str, name: &str) -> Option<&'static Key> {
    KEYS.iter()
        .find(|k| k.section.eq_ignore_ascii_case(section) && k.name.eq_ignore_ascii_case(name))
}

pub fn find_by_field(field: &str) -> Option<&'static Key> {
    KEYS.iter().find(|k| k.field.eq_ignore_ascii_case(field))
}
