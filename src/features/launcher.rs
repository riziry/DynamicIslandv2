//! The launcher overlay: the query, its results, the selection, and the index of installed apps
//! it searches (also used to name apps for notifications and media).
//!
//! Owns all of it. Running a result is the caller's (it may open pages or close the island).

use crate::launcher::{AppIndex, LaunchResult};
use crate::qt;
use crate::store::AppSettings;
use serde_json::{json, Value};

pub struct Launcher {
    query: String,
    sel: usize,
    results: Vec<LaunchResult>,
    apps: AppIndex,
}

/// `image://di/app/<n>` for an indexed app whose icon has loaded, "" otherwise.
fn icon_url(apps: &AppIndex, path: &str) -> String {
    if let Some(pos) = apps.apps.iter().position(|a| a.path == path) {
        let k = format!("app/{}", pos);
        if qt::has_image(&k) {
            return format!("image://di/{}", k);
        }
    }
    String::new()
}

impl Launcher {
    pub fn new() -> Self {
        Self { query: String::new(), sel: 0, results: Vec::new(), apps: AppIndex::new() }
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

    /// Runs the search for the query (empty: no results).
    pub fn refresh(&mut self, s: &AppSettings) {
        let q = self.query.trim().to_string();
        if q.is_empty() {
            self.results.clear();
            self.sel = 0;
        } else {
            self.results = self.apps.search(&q, s);
            if self.sel >= self.results.len() {
                self.sel = 0;
            }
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
                let icon = if r.kind == "app" { icon_url(&self.apps, &r.key) } else { String::new() };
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
                    let icon = if qt::has_image(&k) { format!("image://di/{}", k) } else { String::new() };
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
