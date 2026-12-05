//! The app's other windows: Settings (and the section it's on), the setup wizard (and its step),
//! and the floating To-do window's hand-off flags. The Windows slice also carries install and
//! updater status.
//!
//! Owns which window is open and where it is.

use crate::installer;
use crate::store::is_startup;
use crate::updater::{UpdateState, UpdaterSnapshot};
use serde_json::{json, Value};

pub struct AuxWindows {
    settings_open: bool,
    settings_section: String,
    wizard_open: bool,
    wizard_step: i32,
    /// The floating To-do window is being opened by the pop-out button (so it flies out of the
    /// island) rather than restored at startup (so it just fades in).
    todo_float_from_island: bool,
    /// Bumped to make the floating To-do window come forward (asked for while it's popped out).
    todo_float_ping: u32,
}

/// The Settings section for a name: the sidebar's keys, plus older names and the words people
/// use for them ("theme" → "look").
pub fn settings_section_for(name: &str) -> String {
    let low = name.to_ascii_lowercase();
    let norm = match low.as_str() {
        "island" | "position" => "size",
        "appearance" | "theme" => "look",
        "notifications" | "notify" => "events",
        "behavior" | "behaviour" | "clock" => "visibility",
        "motion" | "animation" | "mouse" => "mouse",
        "lyrics" | "music" => "media",
        "home" | "weather" => "pages",
        "timer" | "todo" | "shelf" => "tools",
        "wallpaper" | "wallpapers" => "launcher",
        "hotkeys" | "keys" => "shortcuts",
        "config" | "renderer" | "data" => "advanced",
        other => other,
    };
    norm.to_string()
}

impl AuxWindows {
    pub fn new() -> Self {
        Self {
            settings_open: false,
            settings_section: "general".to_string(),
            wizard_open: false,
            wizard_step: 0,
            todo_float_from_island: false,
            todo_float_ping: 0,
        }
    }

    pub fn settings_open(&self) -> bool {
        self.settings_open
    }

    pub fn wizard_open(&self) -> bool {
        self.wizard_open
    }

    /// Opens Settings, on `section` if given. Returns the section it opened on when one was asked
    /// for ("about" makes the caller check for updates).
    pub fn open_settings(&mut self, section: Option<&str>) -> Option<String> {
        self.settings_open = true;
        let sec = settings_section_for(section?);
        self.settings_section = sec.clone();
        Some(sec)
    }

    pub fn close_settings(&mut self) {
        self.settings_open = false;
    }

    /// The sidebar moved: remembered for the next push (the window already shows it).
    pub fn set_section(&mut self, sec: String) {
        if !sec.is_empty() {
            self.settings_section = sec;
        }
    }

    /// The wizard replaces Settings while it's open.
    pub fn open_wizard(&mut self, step: i32) {
        self.settings_open = false;
        self.wizard_open = true;
        self.wizard_step = step.clamp(0, 7);
    }

    pub fn close_wizard(&mut self) {
        self.wizard_open = false;
    }

    pub fn set_wizard_step(&mut self, step: i32) {
        self.wizard_step = step.clamp(0, 7);
    }

    pub fn ping_todo_float(&mut self) {
        self.todo_float_ping = self.todo_float_ping.wrapping_add(1);
    }

    pub fn set_todo_float_from_island(&mut self, on: bool) {
        self.todo_float_from_island = on;
    }

    /// The Windows slice.
    pub fn slice(&self, upd: UpdaterSnapshot, first_run: bool) -> Value {
        let state_str = match upd.state {
            UpdateState::Idle => "idle",
            UpdateState::Checking => "checking",
            UpdateState::UpToDate => "upToDate",
            UpdateState::Available => "available",
            UpdateState::Downloading => "downloading",
            UpdateState::Installing => "installing",
            UpdateState::Error => "error",
        };
        json!({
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
            "firstRun": first_run,
            "updater": {
                "state": state_str,
                "latestVersion": upd.latest_version,
                "pageUrl": upd.page_url,
                "hasAsset": !upd.asset_url.is_empty(),
                "error": upd.error,
                "progress": (upd.progress * 100.0).round() as i32,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_section_names_still_lead_somewhere() {
        assert_eq!(settings_section_for("Theme"), "look");
        assert_eq!(settings_section_for("weather"), "pages");
        assert_eq!(settings_section_for("about"), "about");
    }
}
