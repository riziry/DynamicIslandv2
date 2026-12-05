//! The Launcher slice (app search results, commands, clipboard history).

use super::*;

impl AppController {
    pub fn push_launcher(&mut self) {
        let q = self.launcher_query.trim().to_string();
        if q.is_empty() {
            self.launcher_results.clear();
            self.launcher_sel = 0;
        } else {
            self.launcher_results = self.apps.search(&q, &self.store.s);
            if self.launcher_sel >= self.launcher_results.len() {
                self.launcher_sel = 0;
            }
        }

        let results_json: Vec<Value> = self
            .launcher_results
            .iter()
            .enumerate()
            .map(|(idx, r)| {
                let mut icon_url = String::new();
                if r.kind == "app" {
                    if let Some(app_pos) = self.apps.apps.iter().position(|a| a.path == r.key) {
                        let k = format!("app/{}", app_pos);
                        if qt::has_image(&k) {
                            icon_url = format!("image://di/{}", k);
                        }
                    }
                }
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
                    "iconUrl": icon_url,
                    "actionLabel": action_lbl,
                })
            })
            .collect();

        let freq_json: Vec<Value> = if q.is_empty() {
            self.apps
                .frequent(&self.store.s, 8)
                .into_iter()
                .map(|r| {
                    let mut icon_url = String::new();
                    if let Some(pos) = self.apps.apps.iter().position(|a| a.path == r.key) {
                        let k = format!("app/{}", pos);
                        if qt::has_image(&k) {
                            icon_url = format!("image://di/{}", k);
                        }
                    }
                    json!({
                        "name": r.title,
                        "path": r.key,
                        "iconUrl": icon_url,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        let browse_json: Vec<Value> = if q.is_empty() {
            self.apps
                .apps
                .iter()
                .enumerate()
                .take(96)
                .map(|(idx, a)| {
                    let k = format!("app/{}", idx);
                    let icon_url = if qt::has_image(&k) {
                        format!("image://di/{}", k)
                    } else {
                        String::new()
                    };
                    json!({
                        "name": a.name,
                        "path": a.path,
                        "iconUrl": icon_url,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        qt::set_slice(
            SliceId::Launcher,
            &json!({
                "query": self.launcher_query,
                "selected": self.launcher_sel,
                "results": results_json,
                "frequent": freq_json,
                "allApps": browse_json,
                "totalApps": self.apps.apps.len(),
            }),
        );
    }

}
