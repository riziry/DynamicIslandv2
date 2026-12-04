// App search index (AppsFolder COM enumeration + progressive icons), expression calculator,
// local WallpaperService, and OnlineWallpapers (Wallhaven, Konachan, Picsum, Bing).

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

// ============================================================================
// App Index & Launcher Search
// ============================================================================

#[derive(Clone, Debug)]
pub struct AppEntry {
    pub name: String,
    pub path: String, // AUMID or parsing path inside shell:AppsFolder
    pub lower: String,
    pub initials: String,
    pub icon: Option<BgraImage>,
}

#[derive(Clone, Debug)]
pub enum LaunchAction {
    OpenApp { name: String, path: String },
    OpenUrl(String),
    RunCmd(String),
    CopyCalc(String),
    OpenSettings,
    OpenWallpaper,
    OpenPage(&'static str),
    StartTimerMins(u64),
}

#[derive(Clone, Debug)]
pub struct LaunchResult {
    pub kind: &'static str, // "app", "calc", "web", "cmd", "url", "action"
    pub title: String,
    pub sub: String,
    pub glyph: &'static str,
    pub key: String,
    pub icon: Option<BgraImage>,
    pub copy_text: Option<String>,
    pub action: LaunchAction,
    pub score: f64,
}

pub struct AppIndex {
    pub apps: Vec<AppEntry>,
    pub aumid_names: HashMap<String, String>,
    indexing: bool,
}

impl AppIndex {
    pub fn new() -> Self {
        Self {
            apps: Vec::new(),
            aumid_names: HashMap::new(),
            indexing: false,
        }
    }

    pub fn reindex(&mut self, sink: EventSink) {
        if self.indexing {
            return;
        }
        self.indexing = true;
        thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let mut list = enumerate_apps_folder();
            list.sort_by(|a, b| a.lower.cmp(&b.lower));
            sink.send(AppEvent::AppsIndexed(list.clone()));

            // Load icons progressively in batches of 32
            let mut batch: Vec<(usize, BgraImage)> = Vec::with_capacity(32);
            for (idx, app) in list.iter().enumerate() {
                let parsing = format!("shell:AppsFolder\\{}", app.path);
                if let Some(img) = shell_icon(&parsing) {
                    batch.push((idx, img));
                    if batch.len() >= 32 {
                        sink.send(AppEvent::AppIconsBatch(std::mem::take(&mut batch)));
                    }
                }
            }
            if !batch.is_empty() {
                sink.send(AppEvent::AppIconsBatch(batch));
            }
            CoUninitialize();
        });
    }

    pub fn set_indexed(&mut self, list: Vec<AppEntry>) {
        self.indexing = false;
        self.aumid_names.clear();
        for a in &list {
            self.aumid_names
                .insert(a.path.to_ascii_lowercase(), a.name.clone());
        }
        self.apps = list;
    }

    pub fn apply_icon_batch(&mut self, batch: Vec<(usize, BgraImage)>) {
        for (idx, img) in batch {
            if let Some(entry) = self.apps.get_mut(idx) {
                entry.icon = Some(img);
            }
        }
    }

    pub fn frequent(&self, s: &AppSettings, max_n: usize) -> Vec<LaunchResult> {
        let mut ranked: Vec<(&AppEntry, i32)> = self
            .apps
            .iter()
            .filter_map(|a| {
                let c = *s.launch_counts.get(&a.path)?;
                if c > 0 {
                    Some((a, c))
                } else {
                    None
                }
            })
            .collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.lower.cmp(&b.0.lower)));
        ranked
            .into_iter()
            .take(max_n)
            .map(|(a, _)| LaunchResult {
                kind: "app",
                title: a.name.clone(),
                sub: "App".to_string(),
                glyph: "\u{E737}",
                key: a.path.clone(),
                icon: a.icon.clone(),
                copy_text: None,
                action: LaunchAction::OpenApp {
                    name: a.name.clone(),
                    path: a.path.clone(),
                },
                score: 100.0,
            })
            .collect()
    }

    pub fn search(&self, query: &str, s: &AppSettings) -> Vec<LaunchResult> {
        let q = query.trim();
        if q.is_empty() {
            return Vec::new();
        }
        let ql = q.to_lowercase();
        let mut res = Vec::new();

        // Explicit ?web search
        if let Some(rest) = q.strip_prefix('?') {
            let term = rest.trim();
            if !term.is_empty() {
                res.push(LaunchResult {
                    kind: "web",
                    title: format!("Search \"{}\"", term),
                    sub: engine_name(&s.search_engine).to_string(),
                    glyph: "\u{E721}",
                    key: format!("web:{}", term),
                    icon: None,
                    copy_text: None,
                    action: LaunchAction::OpenUrl(search_url(&s.search_engine, term)),
                    score: 1000.0,
                });
            }
            return res;
        }

        // Explicit >cmd or :cmd
        if let Some(rest) = q.strip_prefix('>').or_else(|| q.strip_prefix(':')) {
            let cmd = rest.trim();
            if !cmd.is_empty() {
                res.push(LaunchResult {
                    kind: "cmd",
                    title: cmd.to_string(),
                    sub: "Run in terminal".to_string(),
                    glyph: "\u{E756}",
                    key: format!("cmd:{}", cmd),
                    icon: None,
                    copy_text: None,
                    action: LaunchAction::RunCmd(cmd.to_string()),
                    score: 1000.0,
                });
            }
            return res;
        }

        // Quick "timer <mins>"
        if let Some(rest) = ql.strip_prefix("timer ") {
            if let Ok(mins) = rest.trim().parse::<u64>() {
                if (1..=600).contains(&mins) {
                    res.push(LaunchResult {
                        kind: "action",
                        title: format!("Start a {} min timer", mins),
                        sub: "Island".to_string(),
                        glyph: "\u{E916}",
                        key: format!("timer:{}", mins),
                        icon: None,
                        copy_text: None,
                        action: LaunchAction::StartTimerMins(mins),
                        score: 950.0,
                    });
                }
            }
        }

        // Calculator
        if let Some(ans) = Calc::try_eval(q) {
            res.push(LaunchResult {
                kind: "calc",
                title: ans.clone(),
                sub: format!("{}  ·  Enter to copy", q),
                glyph: "\u{E8EF}",
                key: format!("calc:{}", ans),
                icon: None,
                copy_text: Some(ans.clone()),
                action: LaunchAction::CopyCalc(ans),
                score: 900.0,
            });
        }

        // Direct URL
        if is_url(q) {
            let full = if q.contains("://") {
                q.to_string()
            } else {
                format!("https://{}", q)
            };
            res.push(LaunchResult {
                kind: "url",
                title: q.to_string(),
                sub: "Open in browser".to_string(),
                glyph: "\u{E774}",
                key: full.clone(),
                icon: None,
                copy_text: None,
                action: LaunchAction::OpenUrl(full),
                score: 850.0,
            });
        }

        // Installed Apps
        for a in &self.apps {
            let sc = match_app(a, &ql);
            if sc <= 0.0 {
                continue;
            }
            let c = s.launch_counts.get(&a.path).copied().unwrap_or(0).max(0) as f64;
            res.push(LaunchResult {
                kind: "app",
                title: a.name.clone(),
                sub: "App".to_string(),
                glyph: "\u{E737}",
                key: a.path.clone(),
                icon: a.icon.clone(),
                copy_text: None,
                action: LaunchAction::OpenApp {
                    name: a.name.clone(),
                    path: a.path.clone(),
                },
                score: sc + (c + 1.0).ln() * 12.0,
            });
        }

        // Built-in Island Actions
        let actions = [
            ("Dynamic Island settings", "\u{E713}", "settings preferences", LaunchAction::OpenSettings),
            ("Wallpaper picker", "\u{E91B}", "wallpaper", LaunchAction::OpenWallpaper),
            ("AI chat", "\u{E8BD}", "ai chat claude gemini gpt", LaunchAction::OpenPage("ai")),
            ("Timer", "\u{E916}", "timer", LaunchAction::OpenPage("timer")),
            ("To-do", "\u{E762}", "todo", LaunchAction::OpenPage("todo")),
            ("System monitor", "\u{E9D9}", "system cpu ram", LaunchAction::OpenPage("system")),
        ];
        for (title, glyph, kw, act) in actions {
            if title.to_ascii_lowercase().contains(&ql) || kw.contains(&ql) {
                res.push(LaunchResult {
                    kind: "action",
                    title: title.to_string(),
                    sub: "Island".to_string(),
                    glyph,
                    key: kw.to_string(),
                    icon: None,
                    copy_text: None,
                    action: act,
                    score: 60.0,
                });
            }
        }

        // Prune loose subsequence matches if >= 3 strong app hits exist
        let strong = res
            .iter()
            .filter(|r| r.kind == "app" && r.score >= 50.0)
            .count();
        if strong >= 3 {
            res.retain(|r| r.kind != "app" || r.score >= 50.0);
        }

        res.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        res.truncate(30);

        if res.is_empty() || res[0].kind == "app" || res.iter().all(|r| r.kind != "web") {
            res.push(LaunchResult {
                kind: "web",
                title: format!("Search the web for \"{}\"", q),
                sub: engine_name(&s.search_engine).to_string(),
                glyph: "\u{E721}",
                key: format!("web:{}", q),
                icon: None,
                copy_text: None,
                action: LaunchAction::OpenUrl(search_url(&s.search_engine, q)),
                score: 1.0,
            });
        }
        res
    }
}

unsafe fn enumerate_apps_folder() -> Vec<AppEntry> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let Ok(folder): Result<IShellItem, _> =
        SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)
    else {
        return out;
    };
    let Ok(enum_items): Result<IEnumShellItems, _> = folder.BindToHandler(None, &BHID_EnumItems)
    else {
        return out;
    };

    loop {
        let mut arr: [Option<IShellItem>; 16] = Default::default();
        let mut fetched = 0u32;
        if enum_items.Next(&mut arr, Some(&mut fetched)).is_err() || fetched == 0 {
            break;
        }
        for slot in arr.into_iter().take(fetched as usize) {
            let Some(item) = slot else { continue };
            let name = read_shell_name(&item, SIGDN_NORMALDISPLAY);
            let path = read_shell_name(&item, SIGDN_PARENTRELATIVEPARSING);
            if name.is_empty() || path.is_empty() {
                continue;
            }
            let lower = name.to_lowercase();
            if lower.starts_with("uninstall")
                || lower.contains("uninstaller")
                || lower.ends_with(" readme")
            {
                continue;
            }
            let dedup = format!("{}|{}", lower, path.to_ascii_lowercase());
            if !seen.insert(dedup) {
                continue;
            }
            let initials: String = lower
                .split(|c: char| c.is_whitespace() || matches!(c, '-' | '_' | '.'))
                .filter_map(|w| w.chars().next())
                .collect();
            out.push(AppEntry {
                name,
                path,
                lower,
                initials,
                icon: None,
            });
        }
    }
    out
}

unsafe fn read_shell_name(
    item: &IShellItem,
    sigdn: windows::Win32::UI::Shell::SIGDN,
) -> String {
    let Ok(pwstr) = item.GetDisplayName(sigdn) else {
        return String::new();
    };
    let s = pwstr.to_string().unwrap_or_default();
    CoTaskMemFree(Some(pwstr.0 as *const _));
    s
}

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

pub fn shell_open(url_or_path: &str) {
    let _ = Command::new("cmd.exe")
        .args(["/c", "start", "", url_or_path])
        .spawn();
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

// ============================================================================
// Expression evaluator for the launcher's calculator
// ============================================================================

pub struct Calc;

impl Calc {
    pub fn try_eval(input: &str) -> Option<String> {
        static PCT_OF_RE: OnceLock<Regex> = OnceLock::new();
        static HAS_OP_RE: OnceLock<Regex> = OnceLock::new();
        static ONLY_NUM_RE: OnceLock<Regex> = OnceLock::new();

        let s = input.trim().to_lowercase();
        if s.is_empty() {
            return None;
        }
        let pct_re =
            PCT_OF_RE.get_or_init(|| Regex::new(r"^([\d.,]+)\s*%\s*(of|dari)\s*([\d.,]+)$").unwrap());
        if let Some(cap) = pct_re.captures(&s) {
            let a = cap[1].replace(',', ".").parse::<f64>().ok()?;
            let b = cap[3].replace(',', ".").parse::<f64>().ok()?;
            return Some(Self::fmt(a / 100.0 * b));
        }

        if !s.chars().any(|c| c.is_ascii_digit() || c == ')') {
            return None;
        }
        let op_re = HAS_OP_RE
            .get_or_init(|| Regex::new(r"[+\-*/^%()]|sqrt|sin|cos|tan|log|ln|abs|pi").unwrap());
        if !op_re.is_match(&s) {
            return None;
        }
        let num_re = ONLY_NUM_RE.get_or_init(|| Regex::new(r"^[\d.,]+$").unwrap());
        if num_re.is_match(&s) {
            return None;
        }

        let norm = s.replace('×', "*").replace('÷', "/").replace(',', ".");
        let mut p = CalcParser {
            chars: norm.chars().collect(),
            i: 0,
        };
        let v = p.expr()?;
        p.ws();
        if p.i != p.chars.len() || !v.is_finite() {
            return None;
        }
        Some(Self::fmt(v))
    }

    fn fmt(v: f64) -> String {
        if (v - v.round()).abs() < 1e-10 && v.abs() < 1e15 {
            format!("{:.0}", v.round())
        } else {
            let s = format!("{:.10}", v);
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        }
    }
}

struct CalcParser {
    chars: Vec<char>,
    i: usize,
}

impl CalcParser {
    fn ws(&mut self) {
        while self.i < self.chars.len() && self.chars[self.i].is_whitespace() {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.ws();
        if self.i < self.chars.len() && self.chars[self.i] == c {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        loop {
            if self.eat('+') {
                v += self.term()?;
            } else if self.eat('-') {
                v -= self.term()?;
            } else {
                return Some(v);
            }
        }
    }

    fn term(&mut self) -> Option<f64> {
        let mut v = self.pow()?;
        loop {
            if self.eat('*') {
                v *= self.pow()?;
            } else if self.eat('/') {
                v /= self.pow()?;
            } else if self.eat('%') {
                self.ws();
                if self.i < self.chars.len()
                    && (self.chars[self.i].is_ascii_digit()
                        || self.chars[self.i] == '('
                        || self.chars[self.i] == '.')
                {
                    v %= self.pow()?;
                } else {
                    v /= 100.0;
                }
            } else {
                return Some(v);
            }
        }
    }

    fn pow(&mut self) -> Option<f64> {
        let b = self.unary()?;
        if self.eat('^') {
            Some(b.powf(self.pow()?))
        } else {
            Some(b)
        }
    }

    fn unary(&mut self) -> Option<f64> {
        if self.eat('-') {
            return Some(-self.unary()?);
        }
        if self.eat('+') {
            return self.unary();
        }
        self.atom()
    }

    fn atom(&mut self) -> Option<f64> {
        self.ws();
        if self.eat('(') {
            let v = self.expr()?;
            if !self.eat(')') {
                return None;
            }
            return Some(v);
        }
        let st = self.i;
        while self.i < self.chars.len()
            && (self.chars[self.i].is_ascii_digit() || self.chars[self.i] == '.')
        {
            self.i += 1;
        }
        if self.i > st {
            let num_s: String = self.chars[st..self.i].iter().collect();
            return num_s.parse::<f64>().ok();
        }
        while self.i < self.chars.len() && self.chars[self.i].is_alphabetic() {
            self.i += 1;
        }
        let fn_name: String = self.chars[st..self.i].iter().collect();
        match fn_name.as_str() {
            "pi" => return Some(std::f64::consts::PI),
            "e" => return Some(std::f64::consts::E),
            "" => return None,
            _ => {}
        }
        let a = self.unary()?;
        match fn_name.as_str() {
            "sqrt" => Some(a.sqrt()),
            "sin" => Some((a * std::f64::consts::PI / 180.0).sin()),
            "cos" => Some((a * std::f64::consts::PI / 180.0).cos()),
            "tan" => Some((a * std::f64::consts::PI / 180.0).tan()),
            "log" => Some(a.log10()),
            "ln" => Some(a.ln()),
            "abs" => Some(a.abs()),
            "round" => Some(a.round()),
            _ => None,
        }
    }
}

// ============================================================================
// Local & Online Wallpaper Services
// ============================================================================

#[derive(Clone, Debug)]
pub struct OnlineWall {
    pub id: String,
    pub provider: String,
    pub thumb: String,
    pub full: String,
    pub page: String,
    pub title: String,
    pub res: String,
    pub nsfw: bool,
    pub thumb_img: Option<BgraImage>,
}

pub const ONLINE_PROVIDERS: &[&str] = &["wallhaven", "konachan", "picsum", "bing"];

pub fn online_label(p: &str) -> &'static str {
    match p {
        "wallhaven" => "Wallhaven",
        "konachan" => "Konachan",
        "picsum" => "Unsplash",
        _ => "Bing",
    }
}

pub fn online_sorts(p: &str) -> &'static [&'static str] {
    match p {
        "wallhaven" => &["Top", "Hot", "New", "Random"],
        "konachan" => &["Top", "New", "Random"],
        "picsum" => &["Browse", "Random"],
        _ => &["Daily"],
    }
}

pub fn online_searchable(p: &str) -> bool {
    p == "wallhaven" || p == "konachan"
}

pub fn purity_from_choice(choice: i32) -> &'static str {
    match choice {
        1 => "110",
        2 => "111",
        3 => "001",
        _ => "100",
    }
}

pub fn purity_bits(s: &AppSettings) -> String {
    let b = s.wallhaven_purity_bits.trim();
    if b.len() == 3 && b.contains('1') && b.chars().all(|c| c == '0' || c == '1') {
        b.to_string()
    } else {
        purity_from_choice(s.wallhaven_purity).to_string()
    }
}

fn random_seed() -> u32 {
    static SEED: OnceLock<u32> = OnceLock::new();
    *SEED.get_or_init(|| rand::thread_rng().gen_range(100_000..999_999))
}

fn wall_http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        http_agent_builder()
            .timeout_connect(Duration::from_secs(8))
            .timeout_read(Duration::from_secs(20))
            .timeout(Duration::from_secs(25))
            .user_agent(concat!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) DynamicIsland/", env!("CARGO_PKG_VERSION")))
            .build()
    })
}

fn redact_url(url: &str) -> String {
    if let Some(idx) = url.find("apikey=") {
        let head = &url[..idx + 7];
        let rest = &url[idx + 7..];
        let end = rest.find('&').unwrap_or(rest.len());
        format!("{}***{}", head, &rest[end..])
    } else {
        url.to_string()
    }
}

fn referer_for_url(url: &str) -> &'static str {
    if url.contains("wallhaven.cc") {
        "https://wallhaven.cc/"
    } else if url.contains("konachan.") {
        "https://konachan.net/"
    } else if url.contains("bing.com") {
        "https://www.bing.com/"
    } else {
        ""
    }
}

fn clean_wall_id(raw: &str) -> String {
    let mut out: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.len() > 64 {
        out.truncate(64);
    }
    if out.is_empty() {
        out.push_str("wall");
    }
    out
}

fn http_get_bytes(url: &str, _timeout_secs: u64) -> Result<Vec<u8>, String> {
    let mut req = wall_http_agent().get(url).set("Accept", "*/*");
    let referer = referer_for_url(url);
    if !referer.is_empty() {
        req = req.set("Referer", referer);
    }
    match req.call() {
        Ok(resp) => {
            let mut buf = Vec::new();
            resp.into_reader()
                .take(64 * 1024 * 1024)
                .read_to_end(&mut buf)
                .map_err(|e| e.to_string())?;
            Ok(buf)
        }
        Err(ureq::Error::Status(401, _)) => Err(
            "Wallhaven rejected the API key. Check it, and turn on NSFW in your Wallhaven account settings."
                .to_string(),
        ),
        Err(ureq::Error::Status(429, _)) => {
            Err("Rate limited by provider — wait a few seconds and try again.".to_string())
        }
        Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {}", code)),
        Err(e) => {
            log_write(&format!("online_wall get {}: {}", redact_url(url), e));
            Err(e.to_string())
        }
    }
}

pub fn fetch_online_wallpapers(
    provider_raw: &str,
    sort: i32,
    query: &str,
    page: usize,
    wh_key: &str,
    purity: &str,
    cats: &str,
    atleast: &str,
) -> Result<(Vec<OnlineWall>, bool), String> {
    let provider = if ONLINE_PROVIDERS.contains(&provider_raw) {
        provider_raw
    } else {
        "wallhaven"
    };
    let mut res = Vec::new();
    let query = query.trim();

    if provider == "wallhaven" {
        let sorts = ["toplist", "hot", "date_added", "random"];
        let s = if !query.is_empty() {
            "relevance"
        } else {
            sorts[sort.clamp(0, 3) as usize]
        };
        let wh_key = wh_key.trim();
        let cats_clean = if cats.len() == 3 && cats.contains('1') {
            cats
        } else {
            "111"
        };
        let purity_clean = if purity.len() == 3 && purity.contains('1') {
            purity
        } else {
            "100"
        };
        if purity_clean.as_bytes().get(2) == Some(&b'1') && wh_key.is_empty() {
            return Err(
                "NSFW needs your Wallhaven API key — Settings → Launcher & Wallpapers".to_string(),
            );
        }
        let atleast_param = if atleast.trim().is_empty() {
            String::new()
        } else {
            format!("&atleast={}", urlencoding::encode(atleast.trim()))
        };
        let fetch_one = |purity_clean: &str| -> Result<(Vec<OnlineWall>, bool), String> {
            let mut res = Vec::new();
            let mut url = format!(
                "https://wallhaven.cc/api/v1/search?categories={}&purity={}&sorting={}{}{}{}&ratios=landscape&page={}",
                cats_clean,
                purity_clean,
                s,
                if s == "toplist" { "&topRange=1M" } else { "" },
                if s == "random" {
                    format!("&seed={}", random_seed())
                } else {
                    String::new()
                },
                atleast_param,
                page
            );
            if !query.is_empty() {
                url.push_str(&format!("&q={}", urlencoding::encode(query)));
            }
            if !wh_key.is_empty() {
                url.push_str(&format!("&apikey={}", urlencoding::encode(wh_key)));
            }
            let bytes = http_get_bytes(&url, 20)?;
            let val: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            if let Some(arr) = val.get("data").and_then(|v| v.as_array()) {
                for w in arr {
                    let id = clean_wall_id(&jstr(w, "id"));
                    let thumb = w
                        .get("thumbs")
                        .map(|t| {
                            let lg = jstr(t, "large");
                            if !lg.is_empty() {
                                lg
                            } else {
                                jstr(t, "original")
                            }
                        })
                        .unwrap_or_default();
                    let full = jstr(w, "path");
                    if full.is_empty() || thumb.is_empty() {
                        continue;
                    }
                    res.push(OnlineWall {
                        provider: provider.to_string(),
                        id: id.clone(),
                        full,
                        thumb,
                        page: jstr(w, "url"),
                        res: jstr(w, "resolution"),
                        title: format!("wallhaven {}", id),
                        nsfw: jstr(w, "purity") == "nsfw",
                        thumb_img: None,
                    });
                }
            }
            let cur_p = val
                .get("meta")
                .and_then(|m| m.get("current_page"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1);
            let last_p = val
                .get("meta")
                .and_then(|m| m.get("last_page"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1);
            Ok((res, cur_p < last_p))
        };

        // NSFW together with SFW/Sketchy: Wallhaven ranks them as one list, where SFW crowds the
        // first pages and the NSFW chip looks ignored. Ask for each purity on its own (in
        // parallel) and interleave, so every page really mixes what the chips say.
        let pb = purity_clean.as_bytes();
        if pb[2] == b'1' && (pb[0] == b'1' || pb[1] == b'1') {
            let parts: Vec<&str> = ["100", "010", "001"]
                .into_iter()
                .enumerate()
                .filter(|(i, _)| pb[*i] == b'1')
                .map(|(_, p)| p)
                .collect();
            let results: Vec<Result<(Vec<OnlineWall>, bool), String>> = std::thread::scope(|sc| {
                let handles: Vec<_> = parts
                    .iter()
                    .map(|p| {
                        let f = &fetch_one;
                        sc.spawn(move || f(p))
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|h| h.join().unwrap_or_else(|_| Err("wallhaven fetch panicked".into())))
                    .collect()
            });
            let mut lists = Vec::new();
            let mut more = false;
            for r in results {
                // a failing part (typically NSFW with a bad key) must surface, not silently vanish
                let (list, m) = r?;
                more |= m;
                lists.push(list.into_iter());
            }
            let mut seen = std::collections::HashSet::new();
            loop {
                let mut any = false;
                for it in lists.iter_mut() {
                    if let Some(w) = it.next() {
                        any = true;
                        if seen.insert(w.id.clone()) {
                            res.push(w);
                        }
                    }
                }
                if !any {
                    break;
                }
            }
            return Ok((res, more));
        }
        fetch_one(purity_clean)
    } else if provider == "konachan" {
        let extra = if !query.is_empty() {
            ""
        } else if sort == 0 {
            " order:score"
        } else if sort == 2 {
            " order:random"
        } else {
            ""
        };
        let tags = format!("rating:safe {}{}", query, extra);
        let url = format!(
            "https://konachan.net/post.json?limit=24&page={}&tags={}",
            page,
            urlencoding::encode(tags.trim())
        );
        let bytes = http_get_bytes(&url, 20)?;
        let arr: Vec<serde_json::Value> =
            serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let more = arr.len() >= 24;
        for w in &arr {
            if jstr(w, "rating") != "s" {
                continue;
            }
            let id = clean_wall_id(&jstr(w, "id"));
            let full = {
                let j = jstr(w, "jpeg_url");
                if !j.is_empty() {
                    abs_url(&j)
                } else {
                    abs_url(&jstr(w, "file_url"))
                }
            };
            let thumb = abs_url(&jstr(w, "preview_url"));
            if full.is_empty() || thumb.is_empty() {
                continue;
            }
            res.push(OnlineWall {
                provider: provider.to_string(),
                id: id.clone(),
                full,
                thumb,
                page: format!("https://konachan.net/post/show/{}", id),
                res: format!("{}x{}", jstr(w, "width"), jstr(w, "height")),
                title: format!("konachan {}", id),
                nsfw: false,
                thumb_img: None,
            });
        }
        Ok((res, more))
    } else if provider == "picsum" {
        let pg = if sort == 1 {
            rand::thread_rng().gen_range(1..35)
        } else {
            page
        };
        let url = format!("https://picsum.photos/v2/list?page={}&limit=24", pg);
        let bytes = http_get_bytes(&url, 20)?;
        let arr: Vec<serde_json::Value> =
            serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let more = !arr.is_empty();
        for w in &arr {
            let raw_id = jstr(w, "id");
            if raw_id.is_empty() {
                continue;
            }
            let id = clean_wall_id(&raw_id);
            res.push(OnlineWall {
                provider: provider.to_string(),
                id,
                thumb: format!("https://picsum.photos/id/{}/400/240", raw_id),
                full: format!("https://picsum.photos/id/{}/2560/1440", raw_id),
                page: jstr(w, "url"),
                res: "2560x1440".to_string(),
                title: jstr(w, "author"),
                nsfw: false,
                thumb_img: None,
            });
        }
        Ok((res, more))
    } else {
        if page > 2 {
            return Ok((res, false));
        }
        let idx = if page == 1 { 0 } else { 8 };
        let url = format!(
            "https://www.bing.com/HPImageArchive.aspx?format=js&idx={}&n=8&mkt=en-US",
            idx
        );
        let bytes = http_get_bytes(&url, 20)?;
        let val: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if let Some(arr) = val.get("images").and_then(|v| v.as_array()) {
            for w in arr {
                let b = jstr(w, "urlbase");
                if b.is_empty() {
                    continue;
                }
                let raw_id = b
                    .find("id=")
                    .map(|p| &b[p + 3..])
                    .unwrap_or(b.as_str())
                    .split('&')
                    .next()
                    .unwrap_or("bing");
                let id = clean_wall_id(raw_id);
                let page_link = {
                    let cp = jstr(w, "copyrightlink");
                    if cp.starts_with("http") {
                        cp
                    } else if cp.starts_with('/') {
                        format!("https://www.bing.com{}", cp)
                    } else {
                        String::new()
                    }
                };
                res.push(OnlineWall {
                    provider: provider.to_string(),
                    id,
                    thumb: format!("https://www.bing.com{}_400x240.jpg", b),
                    full: format!("https://www.bing.com{}_UHD.jpg", b),
                    page: page_link,
                    res: "3840x2160".to_string(),
                    title: jstr(w, "title"),
                    nsfw: false,
                    thumb_img: None,
                });
            }
        }
        Ok((res, page < 2))
    }
}

pub fn fetch_online_thumb(url: &str) -> Option<BgraImage> {
    let bytes = http_get_bytes(url, 12).ok()?;
    BgraImage::from_bytes(&bytes, Some(280))
}

pub fn download_online_wall<F>(w: &OnlineWall, dir: &Path, mut on_prog: F) -> Result<String, String>
where
    F: FnMut(f64),
{
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let raw_ext = w
        .full
        .split('?')
        .next()
        .and_then(|p| Path::new(p).extension())
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty() && e.len() <= 4)
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_else(|| "jpg".to_string());
    let ext = if raw_ext == "webp" {
        ".png".to_string()
    } else {
        format!(".{}", raw_ext)
    };
    let safe_id = clean_wall_id(&w.id);
    let dst = dir.join(format!("{}-{}{}", w.provider, safe_id, ext));
    if let Ok(meta) = fs::metadata(&dst) {
        if meta.len() > 2048 {
            on_prog(1.0);
            return Ok(dst.to_string_lossy().into_owned());
        }
    }

    let dl_agent = http_agent_builder()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(45))
        .timeout(Duration::from_secs(75))
        .user_agent(concat!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) DynamicIsland/", env!("CARGO_PKG_VERSION")))
        .build();

    let mut req = dl_agent.get(&w.full).set("Accept", "*/*");
    let referer = referer_for_url(&w.full);
    if !referer.is_empty() {
        req = req.set("Referer", referer);
    }
    let resp = req.call().map_err(|e| {
        log_write(&format!("download_online_wall {}: {}", redact_url(&w.full), e));
        e.to_string()
    })?;
    let total = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);

    let tmp = dir.join(format!("{}-{}.part", w.provider, safe_id));
    let mut reader = resp.into_reader();
    let mut raw_bytes: Vec<u8> = Vec::with_capacity(if total > 0 && total < 32 * 1024 * 1024 {
        total as usize
    } else {
        2 * 1024 * 1024
    });
    let mut buf = [0u8; 65536];
    let mut last_emit = std::time::Instant::now();

    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        raw_bytes.extend_from_slice(&buf[..n]);
        if last_emit.elapsed() >= Duration::from_millis(80) {
            last_emit = std::time::Instant::now();
            let frac = if total > 0 {
                (raw_bytes.len() as f64 / total as f64).clamp(0.05, 0.96)
            } else {
                // Smooth asymptotic progress when server uses chunked transfer without Content-Length
                let mb = raw_bytes.len() as f64 / (1024.0 * 1024.0);
                (1.0 - (-mb * 0.55).exp()).clamp(0.10, 0.92)
            };
            on_prog(frac);
        }
    }

    if raw_bytes.len() < 512 {
        return Err("Downloaded image was empty or incomplete".to_string());
    }

    // If the downloaded bytes are WebP (even when served with a .jpg URL), transcode to PNG so
    // SystemParametersInfoW(SPI_SETDESKWALLPAPER) succeeds on every Windows 10/11 build!
    let is_webp = raw_bytes.len() >= 12 && &raw_bytes[0..4] == b"RIFF" && &raw_bytes[8..12] == b"WEBP";
    if is_webp || raw_ext == "webp" {
        let decoded = image::load_from_memory(&raw_bytes).map_err(|e| e.to_string())?;
        let png_dst = dir.join(format!("{}-{}.png", w.provider, safe_id));
        decoded.save(&png_dst).map_err(|e| e.to_string())?;
        on_prog(1.0);
        return Ok(png_dst.to_string_lossy().into_owned());
    }

    {
        let mut file = File::create(&tmp).map_err(|e| e.to_string())?;
        file.write_all(&raw_bytes).map_err(|e| e.to_string())?;
    }
    if dst.exists() {
        let _ = fs::remove_file(&dst);
    }
    fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
    on_prog(1.0);
    Ok(dst.to_string_lossy().into_owned())
}

fn abs_url(u: &str) -> String {
    if u.starts_with("//") {
        format!("https:{}", u)
    } else {
        u.to_string()
    }
}

fn jstr(v: &serde_json::Value, key: &str) -> String {
    match v.get(key) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

pub fn current_wallpaper_path() -> String {
    unsafe {
        let mut buf = [0u16; 520];
        let _ = SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }
}

pub fn current_wallpaper_seed() -> Color {
    let p = current_wallpaper_path();
    if p.is_empty() {
        return Color::hex("#5b7cfa");
    }
    load_local_wall_thumb(Path::new(&p), 48)
        .map(|img| img.wallpaper_seed())
        .unwrap_or_else(|| Color::hex("#5b7cfa"))
}

pub fn list_local_wallpapers(dir: &str) -> Vec<String> {
    const EXTS: &[&str] = &["jpg", "jpeg", "png", "bmp", "webp", "jfif"];
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<String> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|x| x.to_str())
                    .map(|x| EXTS.iter().any(|k| x.eq_ignore_ascii_case(k)))
                    .unwrap_or(false)
        })
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    files.sort_by(|a, b| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));
    files
}

pub fn load_local_wall_thumb(path: &Path, max_width: u32) -> Option<BgraImage> {
    let bytes = fs::read(path).ok()?;
    BgraImage::from_bytes(&bytes, Some(max_width))
}

pub fn apply_wallpaper_async(path: String, fit: i32, announce: bool, sink: EventSink) {
    thread::spawn(move || {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                w!("Control Panel\\Desktop"),
                0,
                KEY_WRITE,
                &mut hkey,
            )
            .is_ok()
            {
                let style = match fit {
                    1 => "6",
                    2 => "0",
                    3 => "22",
                    _ => "10",
                };
                let st_w = to_wide_str(style);
                let zero_w = to_wide_str("0");
                let _ = RegSetValueExW(
                    hkey,
                    w!("WallpaperStyle"),
                    0,
                    REG_SZ,
                    Some(std::slice::from_raw_parts(
                        st_w.as_ptr() as *const u8,
                        st_w.len() * 2,
                    )),
                );
                let _ = RegSetValueExW(
                    hkey,
                    w!("TileWallpaper"),
                    0,
                    REG_SZ,
                    Some(std::slice::from_raw_parts(
                        zero_w.as_ptr() as *const u8,
                        zero_w.len() * 2,
                    )),
                );
                let _ = RegCloseKey(hkey);
            }

            let wide = to_wide_str(&path);
            if let Err(e) = SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                Some(wide.as_ptr() as *mut _),
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            ) {
                log_write(&format!("wallpaper: {}", e));
            }

            // Windows 11 keeps one wallpaper per virtual desktop; SPI only reaches the current one.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            crate::services::winkeys::set_wallpaper_all_desktops(&path);
            CoUninitialize();
        }

        let p = PathBuf::from(&path);
        let thumb = load_local_wall_thumb(&p, 80);
        let seed = load_local_wall_thumb(&p, 48)
            .map(|img| img.wallpaper_seed())
            .unwrap_or_else(|| Color::hex("#5b7cfa"));
        let _ = unprotect(""); // keep import live
        sink.send(AppEvent::WallpaperApplied {
            path,
            announce,
            thumb,
            seed,
        });
    });
}
