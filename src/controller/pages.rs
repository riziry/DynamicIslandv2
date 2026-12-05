//! Slices of the smaller pages: To-do, Shelf, System stats, Games.

use super::*;

impl AppController {
    pub fn push_todos(&self) {
        let total = self.store.todos.len();
        let done = self.store.todos.iter().filter(|t| t.done).count();
        let count_lbl = if total == 0 {
            String::new()
        } else if done == total {
            format!("All {} done", total)
        } else {
            format!("{} of {} done", done, total)
        };
        let prog = if total > 0 {
            done as f64 / total as f64
        } else {
            0.0
        };
        // `key` is stable across edits / reorders so QML can diff rows (and animate them) instead
        // of rebuilding the whole list on every change.
        let mut seen_keys = std::collections::HashSet::new();
        let rows: Vec<Value> = self
            .store
            .todos
            .iter()
            .enumerate()
            .map(|(idx, it)| {
                let mut key = format!("t{}", it.created);
                let mut n = 1;
                while !seen_keys.insert(key.clone()) {
                    n += 1;
                    key = format!("t{}-{}", it.created, n);
                }
                json!({
                    "key": key,
                    "idx": idx,
                    "text": it.text,
                    "done": it.done,
                    "age": it.age_label(),
                })
            })
            .collect();

        qt::set_slice(
            SliceId::Todos,
            &json!({
                "items": rows,
                "total": total,
                "done": done,
                "max": self.store.s.todo_max,
                "countLabel": count_lbl,
                "progress": prog,
            }),
        );
    }

    pub fn push_shelf(&mut self) {
        self.store.s.shelf_items.retain(|p| {
            let pt = Path::new(p);
            pt.is_file() || pt.is_dir()
        });
        let mut total_bytes = 0u64;
        let mut folders = 0usize;
        let mut items = Vec::new();

        for (idx, path_str) in self.store.s.shelf_items.iter().enumerate() {
            let p = Path::new(path_str);
            let is_dir = p.is_dir();
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(path_str)
                .to_string();
            let ext = if is_dir {
                String::new()
            } else {
                p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_uppercase())
                    .unwrap_or_default()
            };
            let size_lbl = if is_dir {
                folders += 1;
                "Folder".to_string()
            } else {
                let sz = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                total_bytes += sz;
                fmt_bytes(sz as f64)
            };

            let img_key = format!("shelf/{}", idx);
            if let Some(img) = shell_thumb(path_str, 96).or_else(|| file_icon(p)) {
                qt::set_image(img_key.clone(), Arc::new(img));
            }
            let has_img = qt::has_image(&img_key);
            items.push(json!({
                "idx": idx,
                "path": path_str,
                "name": middle_trim(&name, 13),
                "fullName": name,
                "ext": ext,
                "isDir": is_dir,
                "sizeText": size_lbl,
                "iconUrl": if has_img { format!("image://di/{}?n={}", img_key, self.store.s.shelf_items.len()) } else { String::new() },
            }));
        }

        let n = items.len();
        let header = if n == 0 {
            "Shelf".to_string()
        } else {
            format!("Shelf · {} item{}", n, if n == 1 { "" } else { "s" })
        };
        let sub = if n == 0 {
            "Empty".to_string()
        } else if folders > 0 && total_bytes > 0 {
            format!(
                "{} · {} folder{}",
                fmt_bytes(total_bytes as f64),
                folders,
                if folders == 1 { "" } else { "s" }
            )
        } else if folders > 0 {
            format!("{} folder{}", folders, if folders == 1 { "" } else { "s" })
        } else {
            fmt_bytes(total_bytes as f64)
        };

        self.shelf_files = json!({
            "items": items,
            "count": n,
            "header": header,
            "sub": sub,
        });
        self.publish_shelf();
    }

    /// Sends the Shelf slice: the cached file part plus the clipboard history. Cheap (no file
    /// thumbnails), so every copy can call it.
    pub fn publish_shelf(&mut self) {
        let now_l = Local::now();
        let on = self.store.s.clip_history;
        let clips: Vec<Value> = if on {
            self.clips
                .iter()
                .map(|e| {
                    let lines = e.line_count();
                    json!({
                        "key": format!("c{}", e.id),
                        "id": e.id,
                        // a hidden secret's text never leaves Rust: dots until revealed
                        "text": e.preview(220, 7),
                        "secret": e.secret,
                        "revealed": e.revealed,
                        "info": if lines > 1 && (!e.secret || e.revealed) {
                            format!("{} lines", lines)
                        } else if e.secret {
                            "Password".to_string()
                        } else {
                            String::new()
                        },
                        "ago": e.ago(now_l),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        let mut v = self.shelf_files.clone();
        if let Some(o) = v.as_object_mut() {
            o.insert("dragMode".into(), json!(self.store.s.shelf_drag_mode));
            o.insert("keepAfterDrag".into(), json!(self.store.s.shelf_keep_after_drag));
            o.insert("max".into(), json!(self.store.s.shelf_max));
            o.insert("clipOn".into(), json!(on));
            o.insert("clipCount".into(), json!(clips.len()));
            o.insert("clips".into(), json!(clips));
        }
        qt::set_slice(SliceId::Shelf, &v);
    }

    /// Cheap counters on this thread; the slow WMI temperature query runs on a worker and
    /// arrives later as `AppEvent::CpuTempRead`, so the System page opens without a stall.
    pub(crate) fn refresh_stats(&mut self) {
        self.sys_stats.sample_sync();
        if self.sys_stats.begin_temp_read() {
            let sink = self.sink.clone();
            std::thread::spawn(move || {
                let t = crate::services::power_sys::read_cpu_temp_blocking();
                sink.send(AppEvent::CpuTempRead(t));
            });
        }
        self.push_stats();
    }

    pub fn push_stats(&self) {
        let t = self.tokens();
        let st = &self.sys_stats.latest;
        let load_col = |f: f64| -> String {
            if f >= 0.90 {
                t.red.to_qml()
            } else if f >= 0.70 {
                t.orange.to_qml()
            } else {
                t.accent.to_qml()
            }
        };

        let cpu_f = st.cpu.clamp(0.0, 1.0);
        let mem_f = if st.mem_total > 0 {
            (st.mem_used as f64 / st.mem_total as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let disk_f = if st.disk_total > 0 {
            (st.disk_used as f64 / st.disk_total as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let disk_free = st.disk_total.saturating_sub(st.disk_used);

        let cpu_sub = if let Some(tc) = st.temp_c {
            format!("{:.0}°C", tc)
        } else if cpu_f >= 0.70 {
            "Busy".to_string()
        } else {
            "Normal".to_string()
        };

        let up_mins = st.uptime_ms / 60_000;
        let up_days = up_mins / 1440;
        let up_hrs = (up_mins % 1440) / 60;
        let up_rem_m = up_mins % 60;
        let up_txt = if up_days > 0 {
            format!("Up {}d {}h {}m", up_days, up_hrs, up_rem_m)
        } else {
            format!("Up {}h {}m", up_hrs, up_rem_m)
        };

        let hist: Vec<f64> = self.sys_stats.history.iter().copied().collect();

        qt::set_slice(
            SliceId::Stats,
            &json!({
                "cpu": cpu_f,
                "cpuPct": (cpu_f * 100.0).round() as i32,
                "cpuColor": load_col(cpu_f),
                "cpuSub": cpu_sub,
                "mem": mem_f,
                "memPct": (mem_f * 100.0).round() as i32,
                "memColor": load_col(mem_f),
                "memSub": format!("{} / {}", fmt_bytes(st.mem_used as f64), fmt_bytes(st.mem_total as f64)),
                "disk": disk_f,
                "diskPct": (disk_f * 100.0).round() as i32,
                "diskColor": load_col(disk_f),
                "diskSub": format!("{} free", fmt_bytes(disk_free as f64)),
                "uptime": up_txt,
                "processes": format!("{} processes", st.proc_count),
                "virtualMem": format!("Virtual {} / {}", fmt_bytes(st.commit_used as f64), fmt_bytes(st.commit_total as f64)),
                "history": hist,
            }),
        );
    }

    pub fn push_games(&self) {
        let now = Instant::now();
        let t = self.tokens();
        let js = self.games.to_json(&self.store.s, &t, now);
        qt::set_slice(SliceId::Games, &js);
    }

}
