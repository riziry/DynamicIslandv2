//! The app search index (AppsFolder COM enumeration, progressive icons) and search.

use super::*;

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
    /// A countdown of this many seconds.
    StartTimerSecs(u64),
    /// Open a file or folder found by the file search.
    OpenFile(String),
    /// Run one of the user's commands (config file: `commands { name = … }`) by name.
    RunCommand(String),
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

        // A timer: "5 min", "1h30", "90s", "timer 25", "5 menit" …
        if let Some(secs) = parse_timer(q) {
            let ends = chrono::Local::now() + chrono::Duration::seconds(secs as i64);
            let ends = ends.format(if s.clock_24h { "%H:%M" } else { "%-I:%M %p" });
            res.push(LaunchResult {
                kind: "action",
                title: format!("Start a {} timer", fmt_duration(secs)),
                sub: format!("Timer  ·  ends at {}", ends),
                glyph: "\u{E916}",
                key: format!("timer:{}", secs),
                icon: None,
                copy_text: None,
                action: LaunchAction::StartTimerSecs(secs),
                score: 950.0,
            });
        }

        // Your own commands (config file), by name: the exact name first of all
        for (name, line) in &s.commands {
            let n = name.to_lowercase();
            let score = if n == ql {
                960.0
            } else if n.starts_with(&ql) {
                120.0
            } else if ql.len() >= 2 && n.contains(&ql) {
                55.0
            } else {
                continue;
            };
            res.push(LaunchResult {
                kind: "cmd",
                title: crate::features::pages::command_label(name),
                sub: line.clone(),
                glyph: match crate::features::pages::command_glyph(line) {
                    "terminal" => "\u{E756}",
                    "globe" => "\u{E774}",
                    "settings" => "\u{E713}",
                    "folder" => "\u{E8B7}",
                    "file" => "\u{E8A5}",
                    _ => "\u{E737}",
                },
                key: format!("command:{}", name),
                icon: None,
                copy_text: None,
                action: LaunchAction::RunCommand(name.clone()),
                score,
            });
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
            (concat!(env!("FLUX_APP_NAME"), " settings"),"\u{E713}", "settings preferences flux island dynamic island", LaunchAction::OpenSettings),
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

pub(super) unsafe fn enumerate_apps_folder() -> Vec<AppEntry> {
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

pub(super) unsafe fn read_shell_name(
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

