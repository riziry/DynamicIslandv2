pub mod audio;
pub mod brightness;
pub mod hotkeys;
pub mod media;
pub mod net_bt;
pub mod notify;
pub mod power_sys;
pub mod privacy;
pub mod visualizer;
pub mod winkeys;

use crate::gfx::BgraImage;
use crate::theme::Color;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::Sender;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_WAKE: u32 = WM_APP + 42;

static TARGET_HWND: AtomicIsize = AtomicIsize::new(0);

pub fn set_wake_hwnd(hwnd: HWND) {
    TARGET_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
}

#[derive(Clone)]
pub struct EventSink {
    tx: Sender<AppEvent>,
}

impl EventSink {
    pub fn new(tx: Sender<AppEvent>) -> Self {
        Self { tx }
    }

    pub fn send(&self, ev: AppEvent) {
        let _ = self.tx.send(ev);
        crate::qt::wake_main_thread();
        let raw = TARGET_HWND.load(Ordering::SeqCst);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(HWND(raw as *mut _), WM_APP_WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

#[derive(Clone, Debug)]
pub enum AppEvent {
    /// The config file (or a file it sources) was saved.
    ConfigChanged,
    Ipc(Vec<String>),
    HotkeyPressed(i32),
    BounceHotkey,
    ClipboardUpdated,
    PowerBroadcast,
    DisplayChanged,
    AudioRehook,
    VolumeChanged {
        level: f32,
        muted: bool,
    },
    MicMuteChanged {
        muted: bool,
    },
    BrightnessChanged(i32),
    NetworkChanged {
        state: String,
        ssid: String,
    },
    BluetoothChanged {
        name: String,
        connected: bool,
    },
    MediaUpdated(media::MediaSnapshot),
    MediaSessionsCount(usize),
    AppNotification {
        app: String,
        aumid: String,
        title: String,
        body: String,
        icon: Option<BgraImage>,
    },
    NotifyStatus(String),
    OutsideMouseDown {
        x: i32,
        y: i32,
    },
    WindowTopologyChanged,
    WinKeyAction(String),
    AppsIndexed(Vec<crate::launcher::AppEntry>),
    /// The launcher's file index finished building (`gen`: which build it answers).
    FilesIndexed {
        gen: u32,
        index: std::sync::Arc<crate::launcher::FileIndex>,
    },
    AppIconsBatch(Vec<(usize, BgraImage)>),
    WallpaperApplied {
        path: String,
        announce: bool,
        thumb: Option<BgraImage>,
        seed: Color,
    },
    LocalWallThumb {
        gen: u32,
        idx: usize,
        img: BgraImage,
    },
    OnlineWallsLoaded {
        gen: u32,
        items: Result<(Vec<crate::launcher::OnlineWall>, bool), String>,
    },
    OnlineWallThumb {
        gen: u32,
        provider: String,
        id: String,
        img: BgraImage,
        blurred: Option<BgraImage>,
    },
    OnlineWallDownloadProgress {
        provider: String,
        id: String,
        frac: f64,
    },
    OnlineWallDownloaded {
        provider: String,
        id: String,
        apply: bool,
        result: Result<String, String>,
    },
    AiStatusUpdated(std::collections::HashMap<String, crate::ai::AiStatus>),
    AiStreamDelta(String),
    AiThinking,
    AiDone {
        provider: String,
        model: String,
        method: String,
        reply: String,
        blocks: Option<Vec<serde_json::Map<String, serde_json::Value>>>,
        new_session: Option<String>,
        err: Option<String>,
        action: String,
    },
    AiModelsLoaded {
        provider: String,
        models: Vec<(String, String)>,
    },
    AiUsageLoaded {
        provider: String,
        usage: crate::ai::UsageInfo,
    },
    SudokuGenerated {
        diff: String,
        sol: [i32; 81],
        puz: [i32; 81],
    },
    CpuTempRead(Option<f64>),
    UpdaterStateChanged,
    UpdaterAutoFound(String),
    UpdaterRestart,
    WeatherLoaded {
        gen: u32,
        res: Result<crate::weather::WeatherNow, String>,
    },
    PrivacyChanged(privacy::PrivacyState),
    LyricsLoaded {
        gen: u32,
        res: Result<Option<crate::lyrics::Lyrics>, String>,
    },
}
