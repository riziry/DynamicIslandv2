//! File search for the launcher: the names of the files and folders in the user's everyday folders
//! (Desktop, Documents, Downloads, Pictures, Music, Videos, OneDrive, or the folders set in
//! Settings), indexed on a background thread and kept in memory, so a search is a scan of names
//! that takes a few milliseconds.
//!
//! Windows' own search index was the first choice, but on a real PC it held 408 entries for a
//! Documents folder of thousands of files (and none at all for some projects in it): searches
//! through it missed files the user knew were there. This index sees everything it walks.
//!
//! Not walked: hidden and system folders, folders whose name starts with `.` (`.git`, `.cargo`
//! …), dependency and cache folders (`node_modules`, `__pycache__`, anything holding a
//! `CACHEDIR.TAG`, like Rust's `target`), and hidden or system files.

use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::UI::Shell::{
    SHGetKnownFolderPath, FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music,
    FOLDERID_Pictures, FOLDERID_Videos, KNOWN_FOLDER_FLAG,
};

/// The index stops growing here (about 12 MB): a folder that big is mostly not what people search.
pub const MAX_ENTRIES: usize = 250_000;
const MAX_DEPTH: u8 = 16;

const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;

struct Dir {
    path: Box<str>,
    depth: u8,
}

struct Entry {
    name: Box<str>,
    /// index into `dirs`: the folder it's in
    dir: u32,
    /// days since 1970 it was last changed (recent files rank a little higher)
    day: u16,
    is_dir: bool,
}

/// The names under the searched folders.
pub struct FileIndex {
    dirs: Vec<Dir>,
    entries: Vec<Entry>,
    /// stopped at `MAX_ENTRIES`
    pub truncated: bool,
    pub took: Duration,
}

impl std::fmt::Debug for FileIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FileIndex({} entries, {} folders, {:?})", self.entries.len(), self.dirs.len(), self.took)
    }
}

/// A file or folder that matched.
#[derive(Clone, Debug, PartialEq)]
pub struct FileHit {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    /// the folder it's in, as the launcher shows it ("Documents\Work")
    pub folder: String,
}

fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

/// The user's own folder (C:\Users\<name>).
pub fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default()
}

/// The folders searched when Settings names none: Desktop, Documents, Downloads, Pictures, Music,
/// Videos (wherever Windows keeps them, OneDrive included) and the OneDrive folder.
pub fn default_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = [
        &FOLDERID_Desktop,
        &FOLDERID_Documents,
        &FOLDERID_Downloads,
        &FOLDERID_Pictures,
        &FOLDERID_Music,
        &FOLDERID_Videos,
    ]
    .into_iter()
    .filter_map(known_folder)
    .collect();
    if let Some(od) = std::env::var_os("OneDrive") {
        roots.push(PathBuf::from(od));
    }
    tidy_roots(roots)
}

/// Existing folders only, each once, and none inside another (it's walked with its parent).
pub fn tidy_roots(roots: Vec<PathBuf>) -> Vec<PathBuf> {
    let low = |p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    let mut out: Vec<PathBuf> = Vec::new();
    for r in roots.into_iter().filter(|r| r.is_dir()) {
        let lr = low(&r);
        if out.iter().any(|o| {
            let lo = low(o);
            lr == lo || lr.starts_with(&format!("{}\\", lo))
        }) {
            continue;
        }
        out.retain(|o| !low(o).starts_with(&format!("{}\\", lr)));
        out.push(r);
    }
    out
}

/// A folder not worth walking: `.git`, `node_modules`, caches …
fn skip_dir(name: &str) -> bool {
    name.starts_with('.')
        || name.starts_with('$')
        || ["node_modules", "__pycache__", "site-packages", "bower_components", "PackageCache"]
            .iter()
            .any(|n| name.eq_ignore_ascii_case(n))
}

/// Builds the index on the calling (worker) thread at background priority, CPU and disk, so a
/// walk of a big folder never slows what the user is doing.
pub fn build_in_background(roots: &[PathBuf]) -> FileIndex {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
    }
    FileIndex::build(roots)
}

fn day_of(t: std::io::Result<SystemTime>) -> u16 {
    t.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| (d.as_secs() / 86_400).min(u16::MAX as u64) as u16)
        .unwrap_or(0)
}

/// Today, in the index's days.
pub fn today() -> u16 {
    day_of(Ok(SystemTime::now()))
}

impl FileIndex {
    /// Walks `roots` (slow: seconds for a big Documents folder; run it on a worker thread).
    pub fn build(roots: &[PathBuf]) -> FileIndex {
        let t0 = Instant::now();
        let mut idx = FileIndex { dirs: Vec::new(), entries: Vec::new(), truncated: false, took: Duration::ZERO };
        let mut stack: Vec<u32> = Vec::new();
        for r in roots {
            idx.dirs.push(Dir { path: r.to_string_lossy().into(), depth: 0 });
            stack.push((idx.dirs.len() - 1) as u32);
        }
        'walk: while let Some(di) = stack.pop() {
            let (dir_path, depth) = {
                let d = &idx.dirs[di as usize];
                (PathBuf::from(&*d.path), d.depth)
            };
            let Ok(rd) = std::fs::read_dir(&dir_path) else { continue };
            let listing: Vec<std::fs::DirEntry> = rd.flatten().collect();
            // a cache folder (Rust's target, many build tools): its contents are noise
            if listing.iter().any(|e| e.file_name() == "CACHEDIR.TAG") {
                continue;
            }
            for e in listing {
                let Ok(meta) = e.metadata() else { continue };
                if meta.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0 {
                    continue;
                }
                let name = e.file_name().to_string_lossy().into_owned();
                let is_dir = meta.is_dir();
                if is_dir && skip_dir(&name) {
                    continue;
                }
                if idx.entries.len() >= MAX_ENTRIES {
                    idx.truncated = true;
                    break 'walk;
                }
                idx.entries.push(Entry { name: name.into(), dir: di, day: day_of(meta.modified()), is_dir });
                if is_dir && depth < MAX_DEPTH {
                    idx.dirs.push(Dir { path: e.path().to_string_lossy().into(), depth: depth + 1 });
                    stack.push((idx.dirs.len() - 1) as u32);
                }
            }
        }
        idx.took = t0.elapsed();
        idx
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Up to `max` files and folders whose name contains every word of `query`, best first: the
    /// name itself (whole, start, a word's start, anywhere), then recent, near the top, short.
    pub fn search(&self, query: &str, max: usize, today: u16, home: &Path) -> Vec<FileHit> {
        let q = query.trim().to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        if q.chars().count() < 2 || words.is_empty() {
            return Vec::new();
        }
        let mut scored: Vec<(f64, usize)> = Vec::new();
        for (i, e) in self.entries.iter().enumerate() {
            if !words.iter().all(|w| contains_ci(&e.name, w)) {
                continue;
            }
            let name = e.name.to_lowercase();
            let stem = if e.is_dir { name.as_str() } else { name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s) };
            let mut score = if name == q || stem == q {
                100.0
            } else if name.starts_with(&q) {
                85.0
            } else if starts_a_word(&name, &q) {
                70.0
            } else if name.contains(&q) {
                55.0
            } else {
                40.0
            };
            let age = today.saturating_sub(e.day);
            score += match age {
                0..=2 => 12.0,
                3..=7 => 8.0,
                8..=30 => 4.0,
                31..=365 => 1.0,
                _ => 0.0,
            };
            let depth = self.dirs[e.dir as usize].depth as f64;
            score -= (depth - 2.0).clamp(0.0, 10.0) * 0.6;
            score -= name.chars().count() as f64 * 0.03;
            scored.push((score, i));
        }
        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        scored
            .into_iter()
            .take(max)
            .map(|(_, i)| {
                let e = &self.entries[i];
                let dir = &*self.dirs[e.dir as usize].path;
                FileHit {
                    path: Path::new(dir).join(&*e.name).to_string_lossy().into_owned(),
                    name: e.name.to_string(),
                    is_dir: e.is_dir,
                    folder: display_folder(dir, home),
                }
            })
            .collect()
    }
}

/// `needle` (lower case) anywhere in `hay`, ignoring case.
fn contains_ci(hay: &str, needle: &str) -> bool {
    if hay.is_ascii() && needle.is_ascii() {
        let (h, n) = (hay.as_bytes(), needle.as_bytes());
        return n.len() <= h.len() && h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n));
    }
    hay.to_lowercase().contains(needle)
}

/// `q` starts one of the words of `name` ("tax" in "2025 tax return.pdf").
fn starts_a_word(name: &str, q: &str) -> bool {
    name.match_indices(q).any(|(i, _)| {
        name[..i].chars().last().is_some_and(|c| !c.is_alphanumeric())
    })
}

/// The folder as the launcher shows it: inside the user's folder without its start
/// ("Documents\Work"), elsewhere in full.
pub fn display_folder(dir: &str, home: &Path) -> String {
    let h = home.to_string_lossy();
    if !h.is_empty() && dir.len() > h.len() && dir[..h.len()].eq_ignore_ascii_case(&h) && dir.as_bytes()[h.len()] == b'\\' {
        return dir[h.len() + 1..].to_string();
    }
    dir.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::windows::fs::OpenOptionsExt;

    fn tree(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("di-files-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for d in ["Work", "Budget", ".git", r"node_modules\pkg", r"target\debug", "Tax"] {
            fs::create_dir_all(root.join(d)).unwrap();
        }
        for f in [
            r"Work\Budget 2025.xlsx",
            r"Work\notes.txt",
            r"Work\Report Q3 final.docx",
            r"Work\q3.txt",
            r"Tax\2025 tax return.pdf",
            r"Tax\syntax.txt",
            r".git\config",
            r"node_modules\pkg\readme.md",
            r"target\CACHEDIR.TAG",
            r"target\debug\app.exe",
        ] {
            fs::write(root.join(f), b"x").unwrap();
        }
        fs::OpenOptions::new()
            .write(true)
            .create(true)
            .attributes(FILE_ATTRIBUTE_HIDDEN)
            .open(root.join("hidden.txt"))
            .unwrap();
        root
    }

    fn names(hits: &[FileHit]) -> Vec<&str> {
        hits.iter().map(|h| h.name.as_str()).collect()
    }

    #[test]
    fn the_walk_skips_hidden_dependency_and_cache_folders() {
        let root = tree("walk");
        let idx = FileIndex::build(&[root.clone()]);
        let all: Vec<&str> = idx.entries.iter().map(|e| &*e.name).collect();
        for want in ["Work", "Budget", "Budget 2025.xlsx", "notes.txt", "target", "2025 tax return.pdf"] {
            assert!(all.contains(&want), "{want} missing from {all:?}");
        }
        for skip in [".git", "config", "node_modules", "readme.md", "debug", "app.exe", "hidden.txt"] {
            assert!(!all.contains(&skip), "{skip} should be skipped");
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn names_rank_whole_then_start_then_word_then_anywhere() {
        let root = tree("rank");
        let idx = FileIndex::build(&[root.clone()]);
        let today = today();
        // the folder named exactly that, then the file starting with it
        let hits = idx.search("budget", 5, today, &root);
        assert_eq!(names(&hits), ["Budget", "Budget 2025.xlsx"]);
        assert!(hits[0].is_dir);
        assert_eq!(hits[1].folder, "Work");
        // "tax" starts a word in "2025 tax return.pdf", only sits inside "syntax.txt"
        let hits = idx.search("tax", 5, today, &root);
        let pos = |n: &str| names(&hits).iter().position(|h| *h == n).unwrap();
        assert!(pos("Tax") < pos("2025 tax return.pdf"));
        assert!(pos("2025 tax return.pdf") < pos("syntax.txt"));
        // every word, in any order
        assert_eq!(names(&idx.search("q3 report", 5, today, &root)), ["Report Q3 final.docx"]);
        // one letter is too little to search
        assert!(idx.search("b", 5, today, &root).is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn roots_are_existing_and_not_nested() {
        let root = tree("roots");
        let work = root.join("Work");
        let gone = root.join("nope");
        let roots = tidy_roots(vec![work.clone(), root.clone(), gone, root.join("Work\\")]);
        assert_eq!(roots, vec![root.clone()]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn folders_show_relative_to_home() {
        let home = Path::new(r"C:\Users\Alex");
        assert_eq!(display_folder(r"C:\Users\Alex\Documents\Work", home), r"Documents\Work");
        assert_eq!(display_folder(r"C:\Users\Alexander\Documents", home), r"C:\Users\Alexander\Documents");
        assert_eq!(display_folder(r"D:\Projects", home), r"D:\Projects");
        assert!(contains_ci("Résumé Final.pdf", "résumé"));
        assert!(contains_ci("NOTES.TXT", "notes"));
    }

    /// How big and slow the index is on this PC, and a search in it:
    /// `PROBE_FILES=readme cargo test live_file_index -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_file_index() {
        let roots = default_roots();
        println!("roots: {:?}", roots);
        let idx = FileIndex::build(&roots);
        println!("{:?}, truncated: {}", idx, idx.truncated);
        let q = std::env::var("PROBE_FILES").unwrap_or_else(|_| "readme".into());
        let t = Instant::now();
        let hits = idx.search(&q, 10, today(), &home_dir());
        println!("search {:?}: {} µs", q, t.elapsed().as_micros());
        for h in hits {
            println!("  {} {}  ({})", if h.is_dir { "[dir]" } else { "     " }, h.name, h.folder);
        }
    }
}
