//! Persistence, 100% backwards-compatible with v1: settings.json, todos.json, DPAPI-protected keys
//! and the HKCU Run entry. The user's config file (dynamicisland.conf, see `crate::config`) is laid
//! over settings.json when it loads, and gets the app's own changes when it saves.
//!
//! | file        | what's in it                                                               |
//! |-------------|----------------------------------------------------------------------------|
//! | mod.rs      | `Store`: loading and saving settings, the config file and to-dos           |
//! | settings.rs | `AppSettings` (every field, its settings.json name, defaults, normalize)   |
//! | todos.rs    | `TodoItem` (with .NET tick timestamps, as v1 wrote them)                   |
//! | files.rs    | reading JSON, atomic writes, wide strings                                  |
//! | secure.rs   | DPAPI protect / unprotect (v1's format, so saved keys carry over)          |
//! | startup.rs  | starting with Windows (HKCU Run)                                           |

mod settings;
mod todos;
mod files;
mod secure;
mod startup;

pub(crate) use settings::*;
pub(crate) use todos::*;
pub(crate) use files::*;
pub(crate) use secure::*;
pub(crate) use startup::*;

use crate::app_info::{data_dir, log_write};
use crate::config::{config_path, Config};
use base64::Engine;
use chrono::{Datelike, Local, Timelike};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};
use windows::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
pub struct Store {
    pub s: AppSettings,
    pub todos: Vec<TodoItem>,
    pub first_run: bool,
    pub exe_path: PathBuf,
    /// The hand-editable config file (dynamicisland.conf), laid over settings.json.
    pub conf: Config,
    /// What the config file had wrong when the app started (shown once the island is up).
    pub conf_problems: Vec<String>,
}

impl Store {
    pub fn load() -> Self {
        let dir = data_dir();
        let _ = fs::create_dir_all(&dir);
        let settings_path = dir.join("settings.json");
        let todos_path = dir.join("todos.json");

        let mut first_run = false;
        let mut s = if settings_path.exists() {
            match read_json::<AppSettings>(&settings_path) {
                Some(loaded) => loaded,
                None => AppSettings::default(),
            }
        } else {
            first_run = true;
            AppSettings::default()
        };
        s.normalize();

        // The config file wins over settings.json. On the first start with this version it is
        // written from the settings so far, so nothing changes until the user edits it.
        let conf = Config::new(config_path());
        let conf_problems = conf.load(&mut s);

        let todos = if todos_path.exists() {
            read_json::<Vec<TodoItem>>(&todos_path).unwrap_or_default()
        } else {
            Vec::new()
        };

        let exe_path = env::current_exe().unwrap_or_else(|_| PathBuf::from("DynamicIsland.exe"));

        let _ = chrono::Local::now().hour(); // warm up local tz
        Self {
            s,
            todos,
            first_run,
            exe_path,
            conf,
            conf_problems,
        }
    }

    /// Saves settings.json and writes the settings the app changed into the config file.
    pub fn save_settings(&self) {
        self.save_settings_json();
        self.conf.sync(&self.s);
    }

    /// Saves settings.json only (after the config file itself was read: nothing to write back).
    pub fn save_settings_json(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.s) {
            write_atomic(&data_dir().join("settings.json"), json.as_bytes());
        }
    }

    pub fn save_todos(&self) {
        if let Ok(json) = serde_json::to_string(&self.todos) {
            write_atomic(&data_dir().join("todos.json"), json.as_bytes());
        }
    }
}

