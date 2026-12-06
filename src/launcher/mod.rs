//! Launcher and wallpaper backends:
//!
//! | file      | what's in it                                                                  |
//! |-----------|-------------------------------------------------------------------------------|
//! | apps.rs   | the app search index (AppsFolder COM enumeration, progressive icons), search  |
//! | calc.rs   | the expression calculator                                                     |
//! | duration.rs | timer lengths typed in the launcher (`5 min`, `1h30`, `90s`, `5 menit`)     |
//! | local.rs  | local wallpapers: listing, thumbnails, applying                               |
//! | online.rs | online wallpapers (Wallhaven, Konachan, Picsum, Bing): lists and downloads    |
//!
//! mod.rs has opening things: URLs, apps, terminal commands, web search.

mod apps;
mod calc;
mod duration;
mod files;
mod online;
mod local;

pub(crate) use apps::*;
pub(crate) use calc::*;
pub(crate) use duration::*;
pub(crate) use files::*;
pub(crate) use online::*;
pub(crate) use local::*;


use crate::app_info::{http_agent_builder, log_write};
use crate::gfx::{shell_icon, BgraImage};
use crate::services::{AppEvent, EventSink};
use crate::store::{to_wide_str, unprotect, AppSettings};
use crate::theme::Color;
use rand::Rng;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;
use windows::core::w;
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_SZ,
};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem,
    KF_FLAG_DEFAULT, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETDESKWALLPAPER,
    SPI_SETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

fn match_app(a: &AppEntry, q: &str) -> f64 {
    if a.lower.starts_with(q) {
        let diff = (a.lower.len().saturating_sub(q.len())).min(20) as f64;
        return 100.0 - diff * 0.2;
    }
    for (idx, _) in a.lower.match_indices(q) {
        if idx == 0 {
            return 100.0;
        }
        if let Some(prev) = a.lower[..idx].chars().next_back() {
            if prev.is_whitespace() || matches!(prev, '-' | '_' | '.' | '(') {
                return 80.0;
            }
        }
    }
    if q.len() >= 2 && a.initials.starts_with(q) {
        return 70.0;
    }
    if a.lower.contains(q) {
        return 50.0;
    }
    if q.len() >= 3 {
        let mut qi = q.chars().peekable();
        for ch in a.lower.chars() {
            if qi.peek() == Some(&ch) {
                qi.next();
            }
        }
        if qi.peek().is_none() {
            return 20.0;
        }
    }
    0.0
}

fn engine_name(e: &str) -> &'static str {
    match e {
        "duckduckgo" => "DuckDuckGo",
        "bing" => "Bing",
        _ => "Google",
    }
}

fn search_url(engine: &str, term: &str) -> String {
    let enc = urlencoding::encode(term);
    match engine {
        "duckduckgo" => format!("https://duckduckgo.com/?q={}", enc),
        "bing" => format!("https://www.bing.com/search?q={}", enc),
        _ => format!("https://www.google.com/search?q={}", enc),
    }
}

fn is_url(q: &str) -> bool {
    static URL_RE: OnceLock<Regex> = OnceLock::new();
    static NUM_RE: OnceLock<Regex> = OnceLock::new();
    if q.contains(' ') {
        return false;
    }
    let url_re = URL_RE.get_or_init(|| {
        Regex::new(r"(?i)^(https?://)?(localhost|(\d{1,3}\.){3}\d{1,3}|([a-z0-9-]+\.)+[a-z]{2,})(:\d+)?(/\S*)?$").unwrap()
    });
    let num_re = NUM_RE.get_or_init(|| Regex::new(r"^\d+(\.\d+)*$").unwrap());
    url_re.is_match(q) && !num_re.is_match(q)
}

/// Opens a file, folder, URL or `search-ms:` link the way Explorer would. Straight to Windows
/// (not through `cmd /c start`, which read `&`, `^` and `%` in names as commands: a file called
/// `a&b.txt` ran `b.txt`), on a short-lived thread, so a slow program never holds up the island.
pub fn shell_open(url_or_path: &str) {
    shell_execute(url_or_path, "");
}

/// `shell_open` with arguments for a program.
fn shell_execute(file: &str, args: &str) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let target = to_wide_str(file);
    let params = (!args.is_empty()).then(|| to_wide_str(args));
    thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let p = params.as_ref().map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr()));
        let res = ShellExecuteW(None, windows::core::w!("open"), PCWSTR(target.as_ptr()), p, None, SW_SHOWNORMAL);
        // values up to 32 are errors (no program for it, not found …)
        if res.0 as isize <= 32 {
            log_write(&format!("open failed ({}): {}", res.0 as isize, String::from_utf16_lossy(&target[..target.len().saturating_sub(1)])));
        }
        CoUninitialize();
    });
}

/// What a command from the config file's `commands` section does.
#[derive(Debug, PartialEq)]
pub enum CommandLine {
    /// `>winget upgrade --all`: in a terminal
    Terminal(String),
    /// a link (`https://…`, `mailto:…`, `ms-settings:…`, `steam://…`) or a file / folder that exists
    Open(String),
    /// a program and its arguments, as in the Run dialog (quote a path with spaces)
    Program { file: String, args: String },
}

pub fn parse_command_line(line: &str) -> CommandLine {
    let l = line.trim();
    if let Some(cmd) = l.strip_prefix('>') {
        return CommandLine::Terminal(cmd.trim().to_string());
    }
    // a scheme of two letters or more ("C:\…" is a path)
    let is_link = l.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() >= 2 && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    });
    if is_link || Path::new(l).exists() {
        return CommandLine::Open(l.to_string());
    }
    let (file, args) = match l.strip_prefix('"') {
        Some(rest) => match rest.find('"') {
            Some(i) => (&rest[..i], rest[i + 1..].trim()),
            None => (rest, ""),
        },
        None => match l.find(char::is_whitespace) {
            Some(i) => (&l[..i], l[i..].trim()),
            None => (l, ""),
        },
    };
    CommandLine::Program { file: file.to_string(), args: args.to_string() }
}

/// Runs one of the user's commands (`commands { name = … }`).
pub fn run_command_line(line: &str) {
    match parse_command_line(line) {
        CommandLine::Terminal(cmd) => run_terminal_cmd(&cmd),
        CommandLine::Open(target) => shell_open(&target),
        CommandLine::Program { file, args } => shell_execute(&file, &args),
    }
}

#[cfg(test)]
mod command_tests {
    use super::*;

    #[test]
    fn command_lines_read_like_the_run_dialog() {
        use CommandLine::*;
        assert_eq!(parse_command_line(">winget upgrade --all"), Terminal("winget upgrade --all".into()));
        assert_eq!(parse_command_line("https://github.com"), Open("https://github.com".into()));
        assert_eq!(parse_command_line("ms-settings:display"), Open("ms-settings:display".into()));
        assert_eq!(parse_command_line("mailto:me@example.com"), Open("mailto:me@example.com".into()));
        assert_eq!(
            parse_command_line(r#"notepad.exe C:\notes.txt"#),
            Program { file: "notepad.exe".into(), args: r"C:\notes.txt".into() }
        );
        assert_eq!(
            parse_command_line(r#""C:\Program Files\App\app.exe" --new-window"#),
            Program { file: r"C:\Program Files\App\app.exe".into(), args: "--new-window".into() }
        );
        // a folder that exists, spaces and all
        let dir = std::env::temp_dir();
        let d = dir.to_string_lossy().into_owned();
        assert_eq!(parse_command_line(&d), Open(d.clone()));
        // a drive path isn't a link
        assert!(matches!(parse_command_line(r"C:\does-not-exist\x.exe -v"), Program { .. }));
    }
}

pub fn launch_app_entry(path: &str, s: &mut AppSettings) {
    let _ = Command::new("explorer.exe")
        .arg(format!("shell:AppsFolder\\{}", path))
        .spawn();
    let entry = s.launch_counts.entry(path.to_string()).or_insert(0);
    *entry += 1;
}

pub fn run_terminal_cmd(cmd: &str) {
    let _ = Command::new("cmd.exe").args(["/k", cmd]).spawn();
}

