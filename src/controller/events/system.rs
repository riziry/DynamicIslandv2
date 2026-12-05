//! System events: the config file saved, power, displays, audio / mic, brightness, network, Bluetooth, CPU temperature, privacy (camera / mic), the updater and weather.

use super::*;

impl AppController {
    #[allow(unused_variables)]
    pub(super) fn on_system_event(&mut self, ev: AppEvent) {
        let now = Instant::now();
        match ev {
            AppEvent::ConfigChanged => self.reload_config(),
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
            _ => {}
        }
    }
}
