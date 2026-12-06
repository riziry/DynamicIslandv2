use chrono::Local;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

/// Single source of truth: `version` in Cargo.toml (also stamped into the exe's version resource
/// and the Qt bridge by build.rs).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The app's name as people see it; set once in build.rs (`APP_NAME`).
pub const APP_NAME: &str = env!("DI_APP_NAME");
/// GitHub `owner/name` whose Releases feed the in-app updater and the "Open on GitHub" button.
/// Empty = no release source: update checks are skipped and the buttons are hidden.
/// Deliberately NOT the legacy v1 repo (riziry/DynamicIsland): its releases are the old WPF build
/// and would replace this app on "update".
pub const REPO: &str = "riziry/DynamicIslandv2";
pub const USER_AGENT: &str = concat!("DynamicIsland/", env!("CARGO_PKG_VERSION"), " (Windows)");

pub fn http_agent_builder() -> ureq::AgentBuilder {
    static TLS: OnceLock<Arc<ureq::native_tls::TlsConnector>> = OnceLock::new();
    let tls = match TLS.get() {
        Some(c) => Some(Arc::clone(c)),
        None => match ureq::native_tls::TlsConnector::new() {
            Ok(c) => {
                let arc = Arc::new(c);
                let _ = TLS.set(Arc::clone(&arc));
                Some(arc)
            }
            Err(e) => {
                log_write(&format!("TLS init failed: {}", e));
                None
            }
        },
    };
    let builder = ureq::AgentBuilder::new();
    if let Some(c) = tls {
        builder.tls_connector(c)
    } else {
        builder
    }
}

pub fn data_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let base = env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("DynamicIsland")
    })
    .clone()
}

/// When the process started (set first thing in `main`): the start of the startup timeline.
static STARTED: OnceLock<std::time::Instant> = OnceLock::new();

pub fn mark_process_start() {
    let _ = STARTED.set(std::time::Instant::now());
}

/// The startup timeline (DI_DEBUG): `startup +412 ms qml loaded · private 140 MB`, so slow steps
/// and memory jumps show where they happen.
pub fn startup_mark(label: &str) {
    if !debug_enabled() {
        return;
    }
    let ms = STARTED.get().map_or(0, |t| t.elapsed().as_millis());
    log_trace(&format!("startup +{} ms {} · private {} MB", ms, label, private_mb()));
}

/// The process's private memory in MB (for the startup timeline).
pub fn private_mb() -> u64 {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
    use windows::Win32::System::Threading::GetCurrentProcess;
    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
    let ok = unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut c as *mut _ as *mut _,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        )
        .is_ok()
    };
    if ok {
        (c.PrivateUsage / (1024 * 1024)) as u64
    } else {
        0
    }
}

pub fn debug_enabled() -> bool {
    static DBG: OnceLock<bool> = OnceLock::new();
    *DBG.get_or_init(|| env::var("DI_DEBUG").map(|v| v == "1").unwrap_or(false))
}

pub fn log_trace(msg: &str) {
    if debug_enabled() {
        let ts = Local::now().format("%H:%M:%S%.3f");
        log_write(&format!("{} T {}", ts, msg));
    }
}

pub fn log_error(msg: &str) {
    log_write(&format!("ERROR {}", msg));
}

pub fn log_write(msg: &str) {
    // tests make mistakes on purpose (bad config lines …): not into the real error.log
    if cfg!(test) {
        eprintln!("log: {}", msg);
        return;
    }
    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("error.log");
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > 512 * 1024 {
            let _ = fs::remove_file(&path);
        }
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let ts = Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = write!(f, "{} {}\r\n", ts, msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tls_connector_initializes() {
        let conn = ureq::native_tls::TlsConnector::new();
        assert!(conn.is_ok(), "native_tls TlsConnector failed: {:?}", conn.err());
        let _agent = http_agent_builder().build();
    }
}
