//! The System page: CPU, memory, disk, uptime and the 60 s CPU history.
//!
//! Owns the stats sampler. The cheap counters are read on the main thread; the slow WMI
//! temperature query runs on a worker and comes back as `AppEvent::CpuTempRead`.

use crate::physics::fmt_bytes;
use crate::services::power_sys::SystemStats;
use crate::services::{AppEvent, EventSink};
use crate::theme::ThemeTokens;
use serde_json::{json, Value};

pub struct SystemPage {
    stats: SystemStats,
}

impl SystemPage {
    pub fn new() -> Self {
        Self { stats: SystemStats::new() }
    }

    /// Only the cheap counters (keeps the CPU chart filled while the page is closed).
    pub fn sample(&mut self) {
        self.stats.sample_sync();
    }

    /// Fresh counters, and a temperature read on a worker when one is due.
    pub fn refresh(&mut self, sink: &EventSink) {
        self.stats.sample_sync();
        if self.stats.begin_temp_read() {
            let sink = sink.clone();
            std::thread::spawn(move || {
                let t = crate::services::power_sys::read_cpu_temp_blocking();
                sink.send(AppEvent::CpuTempRead(t));
            });
        }
    }

    pub fn on_temp(&mut self, t: Option<f64>) {
        self.stats.finish_temp_read(t);
    }

    /// The Stats slice.
    pub fn slice(&self, t: &ThemeTokens) -> Value {
        let st = &self.stats.latest;
        let load_col = |f: f64| -> String {
            if f >= 0.90 {
                t.red.to_qml()
            } else if f >= 0.70 {
                t.orange.to_qml()
            } else {
                t.accent.to_qml()
            }
        };
        let frac = |used: u64, total: u64| {
            if total > 0 {
                (used as f64 / total as f64).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let cpu_f = st.cpu.clamp(0.0, 1.0);
        let mem_f = frac(st.mem_used, st.mem_total);
        let disk_f = frac(st.disk_used, st.disk_total);
        let disk_free = st.disk_total.saturating_sub(st.disk_used);
        let cpu_sub = if let Some(tc) = st.temp_c {
            format!("{:.0}°C", tc)
        } else if cpu_f >= 0.70 {
            "Busy".to_string()
        } else {
            "Normal".to_string()
        };
        let up_mins = st.uptime_ms / 60_000;
        let (up_days, up_hrs, up_m) = (up_mins / 1440, (up_mins % 1440) / 60, up_mins % 60);
        let up_txt = if up_days > 0 {
            format!("Up {}d {}h {}m", up_days, up_hrs, up_m)
        } else {
            format!("Up {}h {}m", up_hrs, up_m)
        };
        let hist: Vec<f64> = self.stats.history.iter().copied().collect();
        json!({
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
        })
    }
}
