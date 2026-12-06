//! System events: the config file saved, power, displays, audio / mic, brightness, network, Bluetooth, CPU temperature, privacy (camera / mic), the updater and weather.

use super::*;
use crate::features::toasts::{ToastAction, ToastEvent, PRI_SYSTEM};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS};

impl AppController {
    /// How long the system notes (network, Bluetooth, …) stay, from Settings.
    fn system_ms(&self) -> u64 {
        self.store.s.system_ms.max(1500) as u64
    }

    pub(super) fn on_system_event(&mut self, ev: AppEvent) {
        let now = Instant::now();
        let s = &self.store.s;
        match ev {
            AppEvent::ConfigChanged => self.reload_config(),
            AppEvent::PowerBroadcast => {
                self.check_battery_events(true);
                // after a resume the reading can be hours old: refresh soon (once the network is up)
                self.weather.on_resume(Instant::now());
            }
            AppEvent::DisplayChanged => {
                if s.ev_display {
                    let mons = unsafe { GetSystemMetrics(SM_CMONITORS).max(1) };
                    let note = ToastEvent::system("display", PRI_SYSTEM, self.system_ms())
                        .queueable()
                        .glyph("\u{E7F4}")
                        .accent(self.accent())
                        .title("Displays changed")
                        .subtitle(format!("{} display{} connected", mons, if mons == 1 { "" } else { "s" }));
                    self.post_toast(note);
                }
                self.update_topology();
            }
            AppEvent::AudioRehook => {
                if let Some(a) = &mut self.svc.audio {
                    a.rehook();
                }
            }
            AppEvent::VolumeChanged { level, muted } => {
                if let Some(a) = &mut self.svc.audio {
                    a.level = level;
                    a.muted = muted;
                }
                // keep the Media page's volume slider in step with keys, the tray flyout, other apps…
                if self.shell.showing("media") {
                    self.push_media();
                }
                if self.store.s.ev_volume && self.svc.osd_allowed(now) {
                    self.show_volume_osd(level, muted);
                }
            }
            AppEvent::MicMuteChanged { muted } => {
                if s.ev_mic {
                    let t = self.tokens();
                    let note = ToastEvent::system("mic", PRI_SYSTEM, self.system_ms())
                        .glyph(if muted { "\u{F781}" } else { "\u{E720}" })
                        .accent(if muted { t.red.to_qml() } else { t.green.to_qml() })
                        .title(if muted { "Microphone muted" } else { "Microphone on" });
                    self.post_toast(note);
                }
            }
            AppEvent::BrightnessChanged(b) => {
                if s.ev_brightness && self.svc.osd_allowed(now) {
                    self.show_brightness_osd(b);
                }
            }
            AppEvent::NetworkChanged { state, ssid } => {
                if s.ev_network {
                    let t = self.tokens();
                    let (glyph, col, title, sub) = match state.as_str() {
                        "wifi" => ("\u{E701}", t.accent.to_qml(), "Wi-Fi connected", ssid),
                        "eth" => ("\u{E839}", t.accent.to_qml(), "Ethernet connected", String::new()),
                        _ => ("\u{F384}", t.red.to_qml(), "Disconnected", "No internet connection".to_string()),
                    };
                    let note = ToastEvent::system("net", PRI_SYSTEM, self.system_ms())
                        .queueable()
                        .glyph(glyph)
                        .accent(col)
                        .title(title)
                        .subtitle(sub);
                    self.post_toast(note);
                }
            }
            AppEvent::BluetoothChanged { name, connected } => {
                if s.ev_bluetooth {
                    let t = self.tokens();
                    let note = ToastEvent::system(format!("bt:{}", name), PRI_SYSTEM, self.system_ms())
                        .queueable()
                        .glyph("\u{E702}")
                        .accent(if connected { t.accent.to_qml() } else { t.hover.to_qml() })
                        .title(if connected { "Connected" } else { "Disconnected" })
                        .subtitle(name);
                    self.post_toast(note);
                }
            }
            AppEvent::CpuTempRead(t) => {
                self.system.on_temp(t);
                if self.shell.showing("system") {
                    self.push_stats();
                }
            }
            AppEvent::UpdaterStateChanged => self.push_windows(),
            AppEvent::UpdaterAutoFound(ver) => {
                if s.update_notified != ver {
                    self.store.s.update_notified = ver.clone();
                    self.store.save_settings();
                    let note = ToastEvent::system("update-avail", PRI_SYSTEM, 5000)
                        .queueable()
                        .glyph("\u{E896}")
                        .accent(self.accent())
                        .title(format!("{} v{} is available", crate::app_info::APP_NAME, ver))
                        .subtitle("Click to open Settings → About")
                        .on_click(ToastAction::OpenSettings("about"));
                    self.post_toast(note);
                }
            }
            AppEvent::UpdaterRestart => self.restart_app(),
            AppEvent::WeatherLoaded { gen, res } => {
                // an answer for a city / unit that has changed since is dropped
                if self.weather.on_loaded(gen, res, Instant::now()) {
                    self.push_island();
                    self.push_settings();
                }
            }
            AppEvent::PrivacyChanged(p) => {
                crate::app_info::log_trace(&format!(
                    "privacy: camera {:?} microphone {:?}",
                    p.camera, p.mic
                ));
                let note = self.privacy.apply(p);
                if let Some(note) = note.filter(|_| self.store.s.ev_privacy) {
                    let toast = note.toast(&self.tokens(), self.system_ms());
                    self.post_toast(toast);
                }
                self.push_island();
            }
            _ => {}
        }
    }
}
