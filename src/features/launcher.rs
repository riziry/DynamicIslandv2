//! The launcher overlay: the query, its results, the selection, the index of installed apps it
//! searches (also used to name apps for notifications and media), and the index of the user's
//! files (`launcher::files`), built in the background.
//!
//! Owns all of it. Running a result is the caller's (it may open pages or close the island).

use crate::launcher::{
    build_in_background, default_roots, home_dir, tidy_roots, today, AppIndex, FileHit, FileIndex,
    LaunchAction, LaunchResult,
};
use crate::qt;
use crate::services::{AppEvent, EventSink};
use crate::store::AppSettings;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The first file index is built this long after start (out of the way of the first moments).
const FILES_FIRST_BUILD: Duration = Duration::from_secs(20);
/// Opening the launcher with an index older than this builds a fresh one (the old one answers
/// meanwhile).
const FILES_STALE: Duration = Duration::from_secs(10 * 60);
/// Files shown under the apps in a normal search, and in a `/` (files only) search.
const MIXED_FILE_HITS: usize = 5;
const FILE_MODE_HITS: usize = 20;
/// An app match at least this good (its name holds the query) comes before files; weaker ones,
/// letters scattered through the name, come after them.
const STRONG_APP: f64 = 50.0;

const FOLDER_GLYPH: &str = "\u{E8B7}";
const FILE_GLYPH: &str = "\u{E8A5}";

pub struct Launcher {
    query: String,
    sel: usize,
    results: Vec<LaunchResult>,
    /// per result: its icon's key in the image store ("" = none, or an app's own)
    icons: Vec<String>,
    apps: AppIndex,
    files: Option<Arc<FileIndex>>,
    /// bumped when the file search settings change: a build for the old ones is dropped
    files_gen: u32,
    files_building: bool,
    files_built_at: Option<Instant>,
    files_due: Option<Instant>,
}

/// `image://flux/app/<n>` for an indexed app whose icon has loaded, "" otherwise.
fn icon_url(apps: &AppIndex, path: &str) -> String {
    if let Some(pos) = apps.apps.iter().position(|a| a.path == path) {
        let k = format!("app/{}", pos);
        if qt::has_image(&k) {
            return format!("image://flux/{}", k);
        }
    }
    String::new()
}

/// The image-store key of a found file's icon. Most icons depend on the type only, so they're
/// loaded once per extension; programs and shortcuts carry their own.
fn file_icon_key(h: &FileHit) -> String {
    if h.is_dir {
        return "fileicon/folder".to_string();
    }
    let ext = Path::new(&h.path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if matches!(ext.as_str(), "exe" | "lnk" | "ico" | "url" | "appref-ms" | "msc" | "cpl" | "scr") {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        h.path.to_lowercase().hash(&mut hasher);
        format!("fileicon/p/{:x}", hasher.finish())
    } else {
        format!("fileicon/x/{}", ext)
    }
}

/// Loads a found file's icon into the image store the first time its key is needed.
fn ensure_file_icon(key: &str, path: &str) {
    if !qt::has_image(key) {
        if let Some(img) = crate::gfx::file_icon(Path::new(path)) {
            qt::set_image(key.to_string(), Arc::new(img));
        }
    }
}

/// Explorer's own search for `q` in the user's folder (it also looks inside files).
fn explorer_search_url(q: &str) -> String {
    format!(
        "search-ms:query={}&crumb=location:{}",
        urlencoding::encode(q),
        urlencoding::encode(&home_dir().to_string_lossy())
    )
}

impl Launcher {
    pub fn new(now: Instant) -> Self {
        Self {
            query: String::new(),
            sel: 0,
            results: Vec::new(),
            icons: Vec::new(),
            apps: AppIndex::new(),
            files: None,
            files_gen: 0,
            files_building: false,
            files_built_at: None,
            files_due: Some(now + FILES_FIRST_BUILD),
        }
    }

    pub fn apps(&self) -> &AppIndex {
        &self.apps
    }

    pub fn apps_mut(&mut self) -> &mut AppIndex {
        &mut self.apps
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn has_query(&self) -> bool {
        !self.query.is_empty()
    }

    pub fn set_query(&mut self, q: String) {
        self.query = q;
        self.sel = 0;
    }

    pub fn clear_query(&mut self) {
        self.query.clear();
        self.sel = 0;
    }

    /// Arrow keys: moves the selection, wrapping around. False with no results.
    pub fn move_sel(&mut self, delta: isize) -> bool {
        let n = self.results.len() as isize;
        if n == 0 {
            return false;
        }
        self.sel = (((self.sel as isize + delta) % n + n) % n) as usize;
        true
    }

    /// The pointer moved over a result. False when it was already selected (or isn't there).
    pub fn set_sel(&mut self, idx: usize) -> bool {
        if idx < self.results.len() && idx != self.sel {
            self.sel = idx;
            return true;
        }
        false
    }

    pub fn selected(&self) -> usize {
        self.sel
    }

    pub fn result(&self, idx: usize) -> Option<LaunchResult> {
        self.results.get(idx).cloned()
    }

    // --- the file index ---

    /// The launcher opened: if its file index is old (or there is none yet), build one now.
    pub fn files_wanted(&mut self, now: Instant) {
        let stale = self
            .files_built_at
            .map_or(true, |t| now.saturating_duration_since(t) >= FILES_STALE);
        if stale && !self.files_building && self.files_due.map_or(true, |d| d > now) {
            self.files_due = Some(now);
        }
    }

    /// The file search settings changed: the index is built again (an old build is dropped).
    pub fn reset_files(&mut self, now: Instant) {
        self.files_gen = self.files_gen.wrapping_add(1);
        self.files = None;
        self.files_building = false;
        self.files_built_at = None;
        self.files_due = Some(now);
    }

    /// On the tick: starts a build on a background thread when one is due. With file search off,
    /// there's no index at all (no memory, no disk reads).
    pub fn poll_files(&mut self, now: Instant, s: &AppSettings, sink: &EventSink) {
        if !s.file_search {
            self.files = None;
            return;
        }
        match self.files_due {
            Some(due) if now >= due && !self.files_building => {}
            _ => return,
        }
        self.files_due = None;
        self.files_building = true;
        let folders = s.file_search_folders.clone();
        let gen = self.files_gen;
        let sink = sink.clone();
        std::thread::spawn(move || {
            let roots = if folders.is_empty() {
                default_roots()
            } else {
                tidy_roots(folders.iter().map(PathBuf::from).collect())
            };
            let index = build_in_background(&roots);
            sink.send(AppEvent::FilesIndexed { gen, index: Arc::new(index) });
        });
    }

    /// A build finished. False when it was for settings that have changed since (dropped).
    pub fn on_files_indexed(&mut self, gen: u32, index: Arc<FileIndex>, now: Instant) -> bool {
        if gen != self.files_gen {
            return false;
        }
        crate::app_info::log_trace(&format!("file index: {:?} (truncated: {})", index, index.truncated));
        self.files = Some(index);
        self.files_building = false;
        self.files_built_at = Some(now);
        true
    }

    /// How many names the file index holds (None before the first build), and whether a build
    /// is running (Settings shows both).
    pub fn files_status(&self) -> (Option<usize>, bool) {
        (self.files.as_ref().map(|f| f.len()), self.files_building)
    }

    /// Files and folders for `q`, with their icon keys; in a `/` search, Explorer's own search too.
    fn file_results(&self, q: &str, max: usize, s: &AppSettings, files_only: bool) -> Vec<(LaunchResult, String)> {
        let mut out = Vec::new();
        if let (true, Some(idx)) = (s.file_search, &self.files) {
            for h in idx.search(q, max, today(), &home_dir()) {
                let key = file_icon_key(&h);
                ensure_file_icon(&key, &h.path);
                out.push((
                    LaunchResult {
                        kind: "file",
                        title: h.name.clone(),
                        sub: h.folder.clone(),
                        glyph: if h.is_dir { FOLDER_GLYPH } else { FILE_GLYPH },
                        key: h.path.clone(),
                        icon: None,
                        copy_text: None,
                        action: LaunchAction::OpenFile(h.path),
                        score: 0.0,
                    },
                    key,
                ));
            }
        }
        if files_only && !q.is_empty() {
            out.push((
                LaunchResult {
                    kind: "action",
                    title: format!("Search \"{}\" in File Explorer", q),
                    sub: "Windows search · also looks inside files".to_string(),
                    glyph: "\u{E721}",
                    key: format!("explorer:{}", q),
                    icon: None,
                    copy_text: None,
                    action: LaunchAction::OpenUrl(explorer_search_url(q)),
                    score: 0.0,
                },
                String::new(),
            ));
        }
        out
    }

    /// Runs the search for the query (empty: no results). Files come after the apps and before
    /// the web search; `/name` searches files only.
    pub fn refresh(&mut self, s: &AppSettings) {
        let q = self.query.trim().to_string();
        let (results, icons): (Vec<LaunchResult>, Vec<String>) = if q.is_empty() {
            (Vec::new(), Vec::new())
        } else if let Some(fq) = q.strip_prefix('/') {
            self.file_results(fq.trim(), FILE_MODE_HITS, s, true).into_iter().unzip()
        } else {
            let mut res: Vec<(LaunchResult, String)> =
                self.apps.search(&q, s).into_iter().map(|r| (r, String::new())).collect();
            // "?web", ">command" and ":command" are searches of their own
            if !q.starts_with(['?', '>', ':']) {
                let files = self.file_results(&q, MIXED_FILE_HITS, s, false);
                // after the apps whose name holds what was typed, before the loose letter-by-letter
                // guesses ("readme" → README.md above "Defragment and Optimize Drives") and the web
                let at = res
                    .iter()
                    .position(|(r, _)| r.kind == "web" || (r.kind == "app" && r.score < STRONG_APP))
                    .unwrap_or(res.len());
                res.splice(at..at, files);
            }
            res.into_iter().unzip()
        };
        self.results = results;
        self.icons = icons;
        if self.sel >= self.results.len() {
            self.sel = 0;
        }
    }

    /// How tall the overlay is: the full browser without a query, else its rows.
    pub fn overlay_height(&self) -> f64 {
        if self.query.trim().is_empty() {
            return 452.0;
        }
        let rows_h: f64 = self.results.iter().map(|r| if r.kind == "calc" { 54.0 } else { 46.0 }).sum();
        (16.0 + 48.0 + 10.0 + rows_h + 16.0).clamp(146.0, 452.0)
    }

    /// The Launcher slice (run `refresh` first).
    pub fn slice(&self, s: &AppSettings) -> Value {
        let empty = self.query.trim().is_empty();
        let results_json: Vec<Value> = self
            .results
            .iter()
            .enumerate()
            .map(|(idx, r)| {
                let icon = match r.kind {
                    "app" => icon_url(&self.apps, &r.key),
                    _ => match self.icons.get(idx) {
                        Some(k) if !k.is_empty() && qt::has_image(k) => format!("image://flux/{}", k),
                        _ => String::new(),
                    },
                };
                let action_lbl = match r.kind {
                    "calc" => "Copy",
                    "web" => "Search",
                    "cmd" => "Run",
                    "action" => "Go",
                    _ => "Open",
                };
                json!({
                    "idx": idx,
                    "kind": r.kind,
                    "title": r.title,
                    "sub": r.sub,
                    "glyph": r.glyph,
                    "iconUrl": icon,
                    "actionLabel": action_lbl,
                })
            })
            .collect();

        let freq_json: Vec<Value> = if empty {
            self.apps
                .frequent(s, 8)
                .into_iter()
                .map(|r| json!({ "name": r.title, "iconUrl": icon_url(&self.apps, &r.key), "path": r.key }))
                .collect()
        } else {
            Vec::new()
        };

        let browse_json: Vec<Value> = if empty {
            self.apps
                .apps
                .iter()
                .enumerate()
                .take(96)
                .map(|(idx, a)| {
                    let k = format!("app/{}", idx);
                    let icon = if qt::has_image(&k) { format!("image://flux/{}", k) } else { String::new() };
                    json!({ "name": a.name, "path": a.path, "iconUrl": icon })
                })
                .collect()
        } else {
            Vec::new()
        };

        json!({
            "query": self.query,
            "selected": self.sel,
            "results": results_json,
            "frequent": freq_json,
            "allApps": browse_json,
            "totalApps": self.apps.apps.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launcher_with_files(dir: &Path) -> Launcher {
        let mut l = Launcher::new(Instant::now());
        let idx = FileIndex::build(&[dir.to_path_buf()]);
        assert!(l.on_files_indexed(0, Arc::new(idx), Instant::now()));
        l
    }

    fn tree() -> PathBuf {
        let root = std::env::temp_dir().join(format!("di-launcher-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Reports")).unwrap();
        std::fs::write(root.join(r"Reports\Quarterly budget.xlsx"), b"x").unwrap();
        root
    }

    #[test]
    fn files_come_after_apps_and_before_the_web() {
        let root = tree();
        let mut l = launcher_with_files(&root);
        let s = AppSettings::default();
        l.set_query("budget".into());
        l.refresh(&s);
        let kinds: Vec<&str> = l.results.iter().map(|r| r.kind).collect();
        let file = kinds.iter().position(|k| *k == "file").expect("a file result");
        let web = kinds.iter().position(|k| *k == "web").expect("the web search");
        assert!(file < web, "{kinds:?}");
        assert_eq!(l.results[file].title, "Quarterly budget.xlsx");
        // the folder, shown inside the user's folder as Windows shows it there
        let reports = root.join("Reports");
        assert_eq!(l.results[file].sub, crate::launcher::display_folder(&reports.to_string_lossy(), &home_dir()));
        assert!(matches!(&l.results[file].action, LaunchAction::OpenFile(p) if p.ends_with("Quarterly budget.xlsx")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn files_come_before_loose_app_guesses() {
        let root = tree();
        let mut l = launcher_with_files(&root);
        for name in ["Budget Planner", "Bulk Data Grabber Extended Tool"] {
            let lower = name.to_lowercase();
            l.apps_mut().apps.push(crate::launcher::AppEntry {
                name: name.into(),
                path: name.into(),
                initials: lower.split(' ').filter_map(|w| w.chars().next()).collect(),
                lower,
                icon: None,
            });
        }
        l.set_query("budget".into());
        l.refresh(&AppSettings::default());
        let titles: Vec<&str> = l.results.iter().map(|r| r.title.as_str()).collect();
        let pos = |t: &str| titles.iter().position(|x| *x == t).unwrap_or_else(|| panic!("{t} in {titles:?}"));
        assert!(pos("Budget Planner") < pos("Quarterly budget.xlsx"), "{titles:?}");
        assert!(pos("Quarterly budget.xlsx") < pos("Bulk Data Grabber Extended Tool"), "{titles:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn slash_searches_files_only_and_web_searches_stay_web() {
        let root = tree();
        let mut l = launcher_with_files(&root);
        let s = AppSettings::default();
        l.set_query("/report".into());
        l.refresh(&s);
        let kinds: Vec<&str> = l.results.iter().map(|r| r.kind).collect();
        assert_eq!(kinds, ["file", "action"]); // the folder, then Explorer's search
        assert!(l.results[1].title.contains("File Explorer"));
        l.set_query("?budget".into());
        l.refresh(&s);
        assert!(l.results.iter().all(|r| r.kind == "web"));
        // file search off: no files
        let mut off = AppSettings::default();
        off.file_search = false;
        l.set_query("budget".into());
        l.refresh(&off);
        assert!(l.results.iter().all(|r| r.kind != "file"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_index_built_for_old_settings_is_dropped() {
        let mut l = Launcher::new(Instant::now());
        l.reset_files(Instant::now());
        let idx = Arc::new(FileIndex::build(&[]));
        assert!(!l.on_files_indexed(0, idx.clone(), Instant::now()));
        assert!(l.on_files_indexed(1, idx, Instant::now()));
    }
}
