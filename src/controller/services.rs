//! Handles to the OS services the controller talks to. Each runs on its own and reports through
//! `AppEvent`s; these are only the handles for asking them things (set the volume, seek, …).

use crate::features::media::Volume;
use crate::services::audio::AudioService;
use crate::services::brightness::BrightnessService;
use crate::services::hotkeys::{HotkeyManager, MouseOutsideHook, WindowTopologyWatcher};
use crate::services::media::MediaService;
use crate::services::net_bt::{start_network_monitor, BluetoothService};
use crate::services::notify::NotifyService;
use crate::services::visualizer::Visualizer;
use crate::services::winkeys::WinKeysManager;
use crate::services::EventSink;
use crate::store::AppSettings;
use crate::updater::{Updater, UpdaterSnapshot};
use crate::win_msg::WinMsgHost;
use std::time::{Duration, Instant};

/// The shortcuts to register: the island's own actions and your commands' (config file). A
/// command's name can't be an action's (the config file refuses it), so they never collide.
fn all_hotkeys(s: &AppSettings) -> std::collections::HashMap<String, String> {
    let mut all = s.hotkeys.clone();
    for (name, keys) in &s.command_hotkeys {
        all.insert(name.clone(), keys.clone());
    }
    all
}

pub(super) struct Services {
    pub msg_host: Option<WinMsgHost>,
    pub audio: Option<AudioService>,
    pub brightness: Option<BrightnessService>,
    pub media: Option<MediaService>,
    /// Live audio spectrum for the equalizer bars (runs only while bars are visible)
    pub visualizer: Option<Visualizer>,
    pub bt: Option<BluetoothService>,
    pub notify: Option<NotifyService>,
    pub hotkeys: HotkeyManager,
    pub winkeys: Option<WinKeysManager>,
    pub mouse_hook: Option<MouseOutsideHook>,
    pub topo_watcher: Option<WindowTopologyWatcher>,
    pub updater: Option<Updater>,
    /// We changed the volume / brightness ourselves (a slider): no OSD for the echo until then.
    osd_quiet_until: Instant,
}

impl Services {
    pub fn new() -> Self {
        Self {
            msg_host: None,
            audio: None,
            brightness: None,
            media: None,
            visualizer: None,
            bt: None,
            notify: None,
            hotkeys: HotkeyManager::new(),
            winkeys: None,
            mouse_hook: None,
            topo_watcher: None,
            updater: None,
            osd_quiet_until: Instant::now(),
        }
    }

    /// Starts every service (once Qt is up).
    pub fn start(&mut self, sink: &EventSink, s: &AppSettings) {
        let host = WinMsgHost::create(sink.clone());
        let msg_hwnd = host.hwnd;
        self.msg_host = Some(host);
        crate::app_info::startup_mark("  message window");

        self.audio = Some(AudioService::new(sink.clone()));
        crate::app_info::startup_mark("  audio");
        self.brightness = Some(BrightnessService::new(sink.clone()));
        crate::app_info::startup_mark("  brightness");
        self.media = Some(MediaService::new(sink.clone()));
        crate::app_info::startup_mark("  media");
        self.visualizer = Some(Visualizer::new());
        crate::app_info::startup_mark("  visualizer");
        start_network_monitor(sink.clone());
        crate::services::privacy::start_privacy_monitor(sink.clone());
        crate::app_info::startup_mark("  network + privacy");
        self.bt = Some(BluetoothService::new(sink.clone()));
        crate::app_info::startup_mark("  bluetooth");
        self.notify = Some(NotifyService::new(sink.clone()));
        crate::app_info::startup_mark("  notifications");
        self.mouse_hook = Some(MouseOutsideHook::new(sink.clone()));
        self.topo_watcher = Some(WindowTopologyWatcher::new(sink.clone()));
        crate::app_info::startup_mark("  mouse hook + topology");

        let upd = Updater::new(sink.clone());
        if s.auto_check_updates {
            upd.check_async(true);
        }
        self.updater = Some(upd);
        crate::app_info::startup_mark("  updater");

        if !msg_hwnd.0.is_null() {
            self.hotkeys.apply(msg_hwnd, &all_hotkeys(s));
            let mut wk = WinKeysManager::new(sink.clone());
            wk.apply(msg_hwnd, s.linux_win_keys);
            self.winkeys = Some(wk);
        }
    }

    /// Our own volume / brightness change is coming: its echo from the service shows no OSD.
    pub fn quiet_osd(&mut self, now: Instant, ms: u64) {
        self.osd_quiet_until = now + Duration::from_millis(ms);
    }

    /// A volume / brightness change may show its OSD (it isn't the echo of our own).
    pub fn osd_allowed(&self, now: Instant) -> bool {
        now >= self.osd_quiet_until
    }

    /// The volume row of the Media page.
    pub fn volume(&self) -> Volume {
        match &self.audio {
            Some(a) => Volume { level: a.level as f64, muted: a.muted, available: a.available },
            None => Volume { level: 0.5, muted: false, available: false },
        }
    }

    pub fn play_pause(&self) {
        if let Some(ms) = &self.media {
            ms.play_pause();
        }
    }

    /// Registers the hotkeys again (they changed).
    pub fn apply_hotkeys(&mut self, s: &AppSettings) {
        if let Some(host) = &self.msg_host {
            self.hotkeys.apply(host.hwnd, &all_hotkeys(s));
        }
    }

    /// Turns the Linux-style Win key bindings on or off.
    pub fn apply_winkeys(&mut self, s: &AppSettings) {
        if let (Some(host), Some(wk)) = (&self.msg_host, &mut self.winkeys) {
            wk.apply(host.hwnd, s.linux_win_keys);
        }
    }

    /// Clicks outside the island close it: watched only while it's open.
    pub fn watch_outside_clicks(&mut self, on: bool) {
        if let Some(mh) = &mut self.mouse_hook {
            mh.set_active(on);
        }
    }

    pub fn updater_snapshot(&self) -> UpdaterSnapshot {
        self.updater.as_ref().map(|u| u.snapshot()).unwrap_or_default()
    }

    /// Checks for an update unless one is being checked / downloaded already.
    pub fn check_updates_if_idle(&self) {
        if let Some(u) = &self.updater {
            if !u.is_busy() {
                u.check_async(false);
            }
        }
    }
}
