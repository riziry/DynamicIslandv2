//! The config file (dynamicisland.conf) seen from the controller: hot reload when it's saved, what
//! a changed setting has to refresh, and the note shown when the file has a mistake in it.

use super::*;
use crate::app_info::log_write;
use crate::config;

impl AppController {
    /// Starts watching the config file; shows what the file had wrong at startup, if anything.
    pub(crate) fn start_config(&mut self) {
        config::watch::start(self.store.conf.watch.clone(), self.sink.clone());
        let problems = std::mem::take(&mut self.store.conf_problems);
        if !problems.is_empty() {
            self.show_config_problems(&problems);
        }
    }

    /// Reads the config file again and applies what changed, as if each value had been set in
    /// the Settings window.
    pub(crate) fn reload_config(&mut self) {
        // A setting changed in the app but not written yet (a slider's save waits a moment) goes
        // into the file first, so the reload doesn't put the old value back.
        self.store.conf.sync(&self.store.s);

        let before = serde_json::to_value(&self.store.s).unwrap_or(Value::Null);
        let colors_before = self.store.s.color_overrides.clone();
        let problems = self.store.conf.load(&mut self.store.s);
        let after = serde_json::to_value(&self.store.s).unwrap_or(Value::Null);

        let mut changed: Vec<String> = match (before.as_object(), after.as_object()) {
            (Some(b), Some(a)) => a
                .iter()
                .filter(|(k, v)| b.get(*k) != Some(*v))
                .map(|(k, _)| k.to_ascii_lowercase())
                .collect(),
            _ => Vec::new(),
        };
        if self.store.s.color_overrides != colors_before {
            changed.push("theme".into());
        }
        if !changed.is_empty() {
            log_write(&format!("config reloaded: {}", changed.join(", ")));
            self.store.save_settings_json();
            self.after_settings_changed(&changed, Instant::now());
        } else {
            self.push_settings(); // the Settings window lists the file's problems
        }
        if problems.is_empty() {
            if self.config_problem_shown {
                self.config_problem_shown = false;
                self.dismiss_config_note();
            }
        } else {
            self.show_config_problems(&problems);
        }
    }

    /// Refreshes whatever depends on the given settings (settings.json field names, lower case)
    /// after they changed outside the Settings window's own handlers.
    pub(crate) fn after_settings_changed(&mut self, changed: &[String], now: Instant) {
        let has = |k: &str| changed.iter().any(|c| c == k);
        if has("weathercity") || has("weatherfahrenheit") {
            self.reset_weather();
        }
        if has("lyrics") {
            self.reset_lyrics();
        }
        if has("lyricsdelay") {
            self.update_pill_lyric(now);
        }
        if has("cliphistory") && !self.store.s.clip_history {
            self.clips.clear(); // off means forgotten, not hidden
        }
        if has("linuxwinkeys") {
            if let (Some(host), Some(wk)) = (&self.msg_host, &mut self.winkeys) {
                wk.apply(host.hwnd, self.store.s.linux_win_keys);
            }
        }
        if has("hotkeys") {
            if let Some(host) = &self.msg_host {
                self.hotkeys.apply(host.hwnd, &self.store.s.hotkeys);
            }
        }
        if has("donotdisturb") {
            let on = self.store.s.do_not_disturb;
            self.set_do_not_disturb(on);
        }
        if has("onlineprovider") {
            self.wall.online_query.clear();
        }
        let online = [
            "onlineprovider",
            "onlinesort",
            "wallhavenpurity",
            "wallhavenpuritybits",
            "wallhavencategories",
            "wallhavenatleast",
        ];
        if online.iter().any(|k| has(k)) {
            self.invalidate_online_wallpapers();
        }
        if has("renderer") {
            let acc = self.tokens().accent.to_qml();
            self.post_toast(ToastEvent {
                key: "config-restart".into(),
                kind: "system".into(),
                priority: PRI_SYSTEM,
                queueable: true,
                duration_ms: 4000,
                glyph: "\u{E72C}".into(),
                accent: acc,
                title: "Restart to switch the renderer".into(),
                subtitle: "The config file changed it; it applies at the next start".into(),
                body: String::new(),
                app_name: String::new(),
                value: 0.0,
                value_text: String::new(),
                interactive_slider: String::new(),
                icon_url: String::new(),
                count: 1,
                started_at: Instant::now(),
                remain_ms: 4000,
                click_action: ToastAction::None,
            });
        }
        self.push_all_slices();
        self.update_topology();
    }

    fn show_config_problems(&mut self, problems: &[String]) {
        self.config_problem_shown = true;
        let red = self.tokens().red.to_qml();
        let more = if problems.len() > 1 {
            format!(" (+{} more in error.log)", problems.len() - 1)
        } else {
            String::new()
        };
        self.post_toast(ToastEvent {
            key: "config-error".into(),
            kind: "system".into(),
            priority: PRI_SYSTEM,
            queueable: false,
            duration_ms: 7000,
            glyph: "\u{E7BA}".into(),
            accent: red,
            title: "Config file".into(),
            subtitle: format!("{}{}", problems[0], more),
            body: String::new(),
            app_name: String::new(),
            value: 0.0,
            value_text: String::new(),
            interactive_slider: String::new(),
            icon_url: String::new(),
            count: 1,
            started_at: Instant::now(),
            remain_ms: 7000,
            click_action: ToastAction::OpenConfig,
        });
    }

    fn dismiss_config_note(&mut self) {
        if self.active_toast.as_ref().map(|t| t.key == "config-error").unwrap_or(false) {
            self.dismiss_toast();
        }
    }

    /// Opens the config file in the user's editor for .conf files (Notepad if there's none).
    pub(crate) fn open_config_file(&mut self) {
        let path = self.store.conf.path.clone();
        if !path.exists() {
            let _ = self.store.conf.load(&mut self.store.s); // writes a fresh one
        }
        // .conf has no program of its own on a fresh Windows: Notepad then, rather than the
        // "How do you want to open this file?" dialog.
        if has_open_verb(".conf") {
            crate::launcher::shell_open(&path.to_string_lossy());
        } else {
            let _ = std::process::Command::new("notepad.exe").arg(&path).spawn();
        }
    }
}

/// Whether Windows has a program to open files with this extension (`.conf`).
fn has_open_verb(ext: &str) -> bool {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR_EXECUTABLE};
    let mut len = 0u32;
    unsafe {
        AssocQueryStringW(
            ASSOCF_INIT_IGNOREUNKNOWN,
            ASSOCSTR_EXECUTABLE,
            &HSTRING::from(ext),
            &HSTRING::from("open"),
            PWSTR::null(),
            &mut len,
        )
        .is_ok()
            && len > 1
    }
}
