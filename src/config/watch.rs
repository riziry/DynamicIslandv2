//! Notices the config file (or a file it sources) being saved and asks the main thread to reload.
//!
//! A small thread polls the files' modification times twice a second: cheap, works for every
//! editor (some save by writing a new file and renaming it over the old one, which change
//! notifications on the folder report in odd ways), and sees files in other folders via `source`.

use crate::services::{AppEvent, EventSink};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime};

#[derive(Default)]
pub struct WatchList {
    files: Vec<PathBuf>,
    stamps: HashMap<PathBuf, Option<SystemTime>>,
}

impl WatchList {
    /// The files the config is made of now, as they are now (so a write by the app itself, which
    /// calls this right after, doesn't count as a change).
    pub fn set_files(&mut self, files: &[PathBuf]) {
        self.files = files.to_vec();
        self.stamps = files.iter().map(|f| (f.clone(), stamp(f))).collect();
    }

    /// True if any file changed since last seen (and remembers the new times).
    fn poll(&mut self) -> bool {
        let mut changed = false;
        for f in &self.files {
            let now = stamp(f);
            if self.stamps.get(f) != Some(&now) {
                self.stamps.insert(f.clone(), now);
                changed = true;
            }
        }
        changed
    }
}

fn stamp(p: &Path) -> Option<SystemTime> {
    fs::metadata(p).and_then(|m| m.modified()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_is_seen_once_and_the_apps_own_write_not_at_all() {
        let dir = std::env::temp_dir().join(format!("di-watch-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let main = dir.join("a.conf");
        let sourced = dir.join("b.conf");
        fs::write(&main, "x").unwrap();
        fs::write(&sourced, "y").unwrap();
        let mut w = WatchList::default();
        w.set_files(&[main.clone(), sourced.clone()]);
        assert!(!w.poll());

        // an editor saves the sourced file (mtime resolution can be coarse: move it on explicitly)
        fs::write(&sourced, "y2").unwrap();
        let later = SystemTime::now() + Duration::from_secs(5);
        fs::File::options().write(true).open(&sourced).unwrap().set_modified(later).unwrap();
        assert!(w.poll());
        assert!(!w.poll());

        // the app writes the main file and records it right away: no reload for that
        fs::write(&main, "x2").unwrap();
        fs::File::options().write(true).open(&main).unwrap().set_modified(later).unwrap();
        w.set_files(&[main.clone(), sourced.clone()]);
        assert!(!w.poll());

        // a file that disappears (renamed away while saving) counts as a change too
        fs::remove_file(&sourced).unwrap();
        assert!(w.poll());
        let _ = fs::remove_dir_all(&dir);
    }
}

pub fn start(list: Arc<Mutex<WatchList>>, sink: EventSink) {
    let _ = thread::Builder::new()
        .name("config-watch".into())
        .spawn(move || loop {
            thread::sleep(Duration::from_millis(500));
            let changed = list.lock().map(|mut l| l.poll()).unwrap_or(false);
            if changed {
                // editors often write in a few steps: let the file settle before reading it
                thread::sleep(Duration::from_millis(120));
                if let Ok(mut l) = list.lock() {
                    l.poll();
                }
                sink.send(AppEvent::ConfigChanged);
            }
        });
}
