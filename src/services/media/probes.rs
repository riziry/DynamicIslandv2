//! Live checks against whatever is playing on this PC. All ignored; run one with
//! `cargo test --bin DynamicIsland <name> -- --ignored --nocapture` (PROBE_SECS sets how long).
//! They found the Firefox / YouTube Music timeline quirks `PlayClock` deals with (2026-12-05).

use super::*;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowTextW, IsWindowVisible,
};

fn secs(default: u64) -> u64 {
    std::env::var("PROBE_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}

fn stamp() -> String {
    chrono::Local::now().format("%H:%M:%S%.3f").to_string()
}

fn manager() -> GlobalSystemMediaTransportControlsSessionManager {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
    }
    GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .unwrap()
        .get()
        .unwrap()
}

/// Every change of the current player's raw timeline, as Windows has it (no subscriptions,
/// no other reads): `live_raw_log`
#[test]
#[ignore]
fn live_raw_log() {
    let m = manager();
    let t0 = Instant::now();
    let mut last = (0i64, 0i64, 0i64, -1i32, String::new());
    while t0.elapsed() < Duration::from_secs(secs(60)) {
        if let Ok(s) = m.GetCurrentSession() {
            let title = s
                .TryGetMediaPropertiesAsync()
                .ok()
                .and_then(|o| o.get().ok())
                .and_then(|p| p.Title().ok())
                .map(|h| h.to_string())
                .unwrap_or_default();
            let st = s.GetPlaybackInfo().ok().and_then(|i| i.PlaybackStatus().ok()).map(|x| x.0).unwrap_or(-1);
            let tl = s.GetTimelineProperties().unwrap();
            let cur = (
                tl.Position().map(|t| t.Duration).unwrap_or(0),
                tl.EndTime().map(|t| t.Duration).unwrap_or(0),
                tl.LastUpdatedTime().map(|t| t.UniversalTime).unwrap_or(0),
                st,
                title,
            );
            if cur != last {
                println!(
                    "{} RAW status={} pos={:.3} end={:.2} reported {:.2}s ago  {}",
                    stamp(),
                    cur.3,
                    cur.0 as f64 / 1e7,
                    cur.1 as f64 / 1e7,
                    (now_universal_ticks() - cur.2) as f64 / 1e7,
                    cur.4.chars().take(30).collect::<String>()
                );
                last = cur;
            }
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// The island's own media service, as the app runs it: `live_media_service`
#[test]
#[ignore]
fn live_media_service() {
    let (tx, rx) = std::sync::mpsc::channel();
    let _svc = MediaService::new(EventSink::new(tx));
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(secs(15)) {
        if let Ok(AppEvent::MediaUpdated(m)) = rx.recv_timeout(Duration::from_millis(200)) {
            println!(
                "{} SVC playing={} dur={:7.2} pos={:8.3} est={}  {}",
                stamp(),
                m.playing,
                m.duration_secs,
                m.position_secs,
                m.position_estimated,
                m.title.chars().take(30).collect::<String>()
            );
        }
    }
}

unsafe extern "system" fn firefox_windows(h: HWND, lp: LPARAM) -> BOOL {
    let out = &mut *(lp.0 as *mut Vec<(HWND, String)>);
    let mut cls = [0u16; 64];
    let n = GetClassNameW(h, &mut cls);
    if String::from_utf16_lossy(&cls[..n as usize]) == "MozillaWindowClass"
        && IsWindowVisible(h).as_bool()
    {
        let mut t = [0u16; 512];
        let n = GetWindowTextW(h, &mut t);
        out.push((h, String::from_utf16_lossy(&t[..n as usize])));
    }
    true.into()
}

/// The island's media service against YouTube Music's own clock (its "1:23 / 4:29" text, read
/// through UI Automation), at every tick of that clock. Needs the YouTube Music tab in front
/// (a background tab stops updating its clock). The clock text updates on the player's
/// `timeupdate` (about 4×/s), so a mean of about +0.12 s means the island is on time.
/// `PROBE_SECS=60 … live_vs_player`
#[test]
#[ignore]
fn live_vs_player() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
        let mut wins: Vec<(HWND, String)> = Vec::new();
        let _ = EnumWindows(Some(firefox_windows), LPARAM(&mut wins as *mut _ as isize));
        let (hwnd, _) = wins
            .into_iter()
            .find(|w| w.1.contains("YouTube Music"))
            .expect("a Firefox window showing YouTube Music");
        let uia: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
        let root = uia.ElementFromHandle(hwnd).unwrap();
        let texts = uia
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &windows::core::VARIANT::from(UIA_TextControlTypeId.0),
            )
            .unwrap();
        let find = || -> Option<IUIAutomationElement> {
            let all = root.FindAll(TreeScope_Descendants, &texts).ok()?;
            (0..all.Length().unwrap_or(0)).filter_map(|i| all.GetElement(i).ok()).find(|e| {
                let n = e.CurrentName().unwrap_or_default().to_string();
                n.contains(" / ") && n.contains(':')
            })
        };
        // Firefox builds its accessibility tree on the first request
        let mut clock_text = None;
        for _ in 0..20 {
            clock_text = find();
            if clock_text.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(300));
        }
        let clock_text = clock_text.expect("YouTube Music's time text");
        let seconds = |s: &str| -> Option<f64> {
            let cur = s.split(" / ").next()?.trim();
            let mut t = 0.0;
            for p in cur.split(':') {
                t = t * 60.0 + p.trim().parse::<f64>().ok()?;
            }
            Some(t)
        };

        let (tx, rx) = std::sync::mpsc::channel();
        let _svc = MediaService::new(EventSink::new(tx));
        let mut snap: Option<MediaSnapshot> = None;
        let island_pos = |m: &MediaSnapshot| {
            m.position_secs
                + if m.playing { m.timeline_at.elapsed().as_secs_f64() } else { 0.0 }
        };
        let t0 = Instant::now();
        let mut last = clock_text.CurrentName().map(|n| n.to_string()).unwrap_or_default();
        let mut diffs = Vec::new();
        while t0.elapsed() < Duration::from_secs(secs(60)) {
            while let Ok(ev) = rx.try_recv() {
                if let AppEvent::MediaUpdated(m) = ev {
                    snap = Some(m);
                }
            }
            let name = clock_text.CurrentName().map(|n| n.to_string()).unwrap_or_default();
            if name != last {
                if let (Some(v), Some(p), Some(m)) = (seconds(&name), seconds(&last), snap.as_ref()) {
                    if m.playing && (v - p - 1.0).abs() < 1e-6 {
                        let d = island_pos(m) - v;
                        diffs.push(d);
                        println!("{} player {:6.0} | island {:8.3} | island - player = {:+.3}", stamp(), v, island_pos(m), d);
                    }
                }
                last = name;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if !diffs.is_empty() {
            let mean = diffs.iter().sum::<f64>() / diffs.len() as f64;
            let worst = diffs.iter().fold(0.0f64, |a, d| a.max(d.abs()));
            println!("{} ticks: mean {:+.3} s, worst {:.3} s (the clock text lags ~0.12 s)", diffs.len(), mean, worst);
        }
    }
}

/// What's playing, and every LRCLIB record the lookup sees for it, with the one it picks:
/// `live_lyrics_candidates`
#[test]
#[ignore]
fn live_lyrics_candidates() {
    let mgr = manager();
    let s = mgr.GetCurrentSession().expect("a media session");
    let p = s.TryGetMediaPropertiesAsync().unwrap().get().unwrap();
    let title = p.Title().map(|h| h.to_string()).unwrap_or_default();
    let artist = p.Artist().map(|h| h.to_string()).unwrap_or_default();
    let tl = s.GetTimelineProperties().unwrap();
    let dur = (tl.EndTime().unwrap().Duration - tl.StartTime().unwrap().Duration) as f64 / 1e7;
    println!("playing: {:?} by {:?}, {:.2} s", title, artist, dur);
    let agent = crate::app_info::http_agent_builder().build();
    for (a, t) in crate::lyrics::candidates(&title, &artist) {
        let url = format!(
            "https://lrclib.net/api/search?track_name={}&artist_name={}",
            urlencoding::encode(&t),
            urlencoding::encode(&a)
        );
        let v: serde_json::Value = agent.get(&url).call().unwrap().into_json().unwrap();
        println!("search {:?} by {:?}: {} results", t, a, v.as_array().map_or(0, |x| x.len()));
        for r in v.as_array().unwrap().iter().take(12) {
            println!(
                "  #{} {:.0}s synced={} | {} - {}",
                r["id"],
                r["duration"].as_f64().unwrap_or(0.0),
                r["syncedLyrics"].is_string(),
                r["artistName"].as_str().unwrap_or(""),
                r["trackName"].as_str().unwrap_or("")
            );
        }
    }
    match crate::lyrics::fetch(&title, &artist, dur) {
        Ok(Some(crate::lyrics::Lyrics::Synced(l))) => println!("picked: timed, {} lines", l.len()),
        other => println!("picked: {:?}", other.map(|o| o.map(|_| "untimed or instrumental"))),
    }
}
