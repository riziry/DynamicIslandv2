// Windows GlobalSystemMediaTransportControlsSessionManager (SMTC) integration.
use crate::gfx::BgraImage;
use crate::services::{AppEvent, EventSink};
use crate::theme::Color;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP};

#[derive(Clone, Debug)]
pub struct MediaSnapshot {
    pub has_session: bool,
    pub session_count: usize,
    pub has_media: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub source_name: String,
    pub art: Option<Arc<BgraImage>>,
    pub ambient_art: Option<Arc<BgraImage>>,
    pub art_color: Color,
    pub duration_secs: f64,
    pub position_secs: f64,
    /// The app reports no timeline yet (browsers often send none until play / pause / seek):
    /// `position_secs` is our own count since we saw this track start, and the duration is unknown.
    pub position_estimated: bool,
    pub timeline_at: Instant,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            has_session: false,
            session_count: 0,
            has_media: false,
            playing: false,
            title: String::new(),
            artist: String::new(),
            source_name: String::new(),
            art: None,
            ambient_art: None,
            art_color: Color::WHITE,
            duration_secs: 0.0,
            position_secs: 0.0,
            position_estimated: false,
            timeline_at: Instant::now(),
        }
    }
}

enum MediaCmd {
    PlayPause,
    Prev,
    Next,
    SeekFrac(f64),
    CycleSession,
    Refresh,
    UpdateAumidMap(HashMap<String, String>),
}

pub struct MediaService {
    cmd_tx: std::sync::mpsc::Sender<MediaCmd>,
    pub available: Arc< std::sync::atomic::AtomicBool >,
}

impl MediaService {
    pub fn new(sink: EventSink) -> Self {
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<MediaCmd>();
        let available = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let avail_c = available.clone();
        let refresh_tx = cmd_tx.clone();

        thread::spawn(move || {
            if demo_media_enabled() {
                // README screenshots: a made-up track instead of whatever this PC is playing
                avail_c.store(true, std::sync::atomic::Ordering::SeqCst);
                run_demo_media(&sink);
                return;
            }
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(
                    None,
                    windows::Win32::System::Com::COINIT_MULTITHREADED,
                );
            }
            let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                .ok()
                .and_then(|op| op.get().ok());

            let Some(mgr) = mgr else {
                return;
            };
            avail_c.store(true, std::sync::atomic::Ordering::SeqCst);

            // Subscribe to session changes -> trigger Refresh command
            {
                let tx = refresh_tx.clone();
                let _ = mgr.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = tx.send(MediaCmd::Refresh);
                    Ok(())
                }));
            }
            {
                let tx = refresh_tx.clone();
                let _ = mgr.SessionsChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = tx.send(MediaCmd::Refresh);
                    Ok(())
                }));
            }

            let aumid_map: Arc<Mutex<HashMap<String, String>>> =
                Arc::new(Mutex::new(HashMap::new()));
            let mut picked_aumid: Option<String> = None;
            let mut last_art_key = String::new();
            let mut cached_art: Option<Arc<BgraImage>> = None;
            let mut cached_amb: Option<Arc<BgraImage>> = None;
            let mut cached_col = Color::WHITE;

            // Browser post-seek local interpolation state
            let mut tl_known_end = 0.0f64;
            let mut tl_known_track = String::new();
            let mut tl_local_pos = -1.0f64;
            let mut tl_local_at = Instant::now();
            let mut last_playing = false;

            // Local stopwatch for tracks whose app reports no timeline
            let mut first_snapshot = true;
            let mut est_from_start = false;
            let mut est_accum = 0.0f64;
            let mut est_since: Option<Instant> = None;
            // player the last snapshot came from ("" = nothing was playing)
            let mut est_prev_aumid = String::new();

            let pick_active =
                |mgr: &GlobalSystemMediaTransportControlsSessionManager,
                 picked: &mut Option<String>|
                 -> (Option<GlobalSystemMediaTransportControlsSession>, usize) {
                    let list: Vec<GlobalSystemMediaTransportControlsSession> = mgr
                        .GetSessions()
                        .ok()
                        .map(|v| v.into_iter().collect())
                        .unwrap_or_default();
                    let count = list.len();
                    if let Some(want) = picked.as_ref() {
                        if let Some(found) = list.iter().find(|s| {
                            s.SourceAppUserModelId()
                                .map(|id| id.to_string() == *want)
                                .unwrap_or(false)
                        }) {
                            return (Some(found.clone()), count);
                        }
                        *picked = None;
                    }
                    (mgr.GetCurrentSession().ok(), count)
                };

            let _ = refresh_tx.send(MediaCmd::Refresh);

            loop {
                let cmd = cmd_rx
                    .recv_timeout(Duration::from_millis(900))
                    .unwrap_or(MediaCmd::Refresh);

                match cmd {
                    MediaCmd::UpdateAumidMap(m) => {
                        *aumid_map.lock().unwrap() = m;
                    }
                    MediaCmd::PlayPause => {
                        let (ses, _) = pick_active(&mgr, &mut picked_aumid);
                        if let Some(s) = ses {
                            let _ = s.TryTogglePlayPauseAsync().and_then(|o| o.get());
                        } else {
                            tap_media_vk(0xB3);
                        }
                    }
                    MediaCmd::Prev => {
                        let (ses, _) = pick_active(&mgr, &mut picked_aumid);
                        if let Some(s) = ses {
                            let _ = s.TrySkipPreviousAsync().and_then(|o| o.get());
                        } else {
                            tap_media_vk(0xB1);
                        }
                    }
                    MediaCmd::Next => {
                        let (ses, _) = pick_active(&mgr, &mut picked_aumid);
                        if let Some(s) = ses {
                            let _ = s.TrySkipNextAsync().and_then(|o| o.get());
                        } else {
                            tap_media_vk(0xB0);
                        }
                    }
                    MediaCmd::SeekFrac(frac) => {
                        let frac = frac.clamp(0.0, 1.0);
                        let (ses, _) = pick_active(&mgr, &mut picked_aumid);
                        if let Some(s) = ses {
                            if let Ok(tl) = s.GetTimelineProperties() {
                                let start_ticks = tl.StartTime().ok().map(|t| t.Duration).unwrap_or(0);
                                let end_ticks = tl.EndTime().ok().map(|t| t.Duration).unwrap_or(0);
                                let reported_dur =
                                    ((end_ticks - start_ticks) as f64 / 10_000_000.0).max(0.0);
                                let dur = if reported_dur > 1.0 {
                                    reported_dur
                                } else {
                                    tl_known_end
                                };
                                if dur > 1.0 {
                                    tl_known_end = dur;
                                    tl_local_pos = frac * dur;
                                    tl_local_at = Instant::now();
                                    let target_ticks =
                                        start_ticks + (dur * frac * 10_000_000.0).round() as i64;
                                    let _ = s
                                        .TryChangePlaybackPositionAsync(target_ticks)
                                        .and_then(|o| o.get());
                                }
                            }
                        }
                    }
                    MediaCmd::CycleSession => {
                        if let Ok(vec) = mgr.GetSessions() {
                            let list: Vec<_> = vec.into_iter().collect();
                            if list.len() > 1 {
                                let cur_id = pick_active(&mgr, &mut picked_aumid)
                                    .0
                                    .and_then(|s| s.SourceAppUserModelId().ok())
                                    .map(|h| h.to_string())
                                    .unwrap_or_default();
                                let idx = list
                                    .iter()
                                    .position(|s| {
                                        s.SourceAppUserModelId()
                                            .map(|h| h.to_string() == cur_id)
                                            .unwrap_or(false)
                                    })
                                    .unwrap_or(0);
                                let next = &list[(idx + 1) % list.len()];
                                if let Ok(nid) = next.SourceAppUserModelId() {
                                    picked_aumid = Some(nid.to_string());
                                }
                            }
                        }
                    }
                    MediaCmd::Refresh => {}
                }

                // Drain duplicate refreshes
                while let Ok(MediaCmd::Refresh) = cmd_rx.try_recv() {}

                // Snapshot current session
                let (ses, count) = pick_active(&mgr, &mut picked_aumid);
                let Some(s) = ses else {
                    // we have seen "nothing playing", so whatever starts next is seen from its start
                    first_snapshot = false;
                    tl_known_track.clear();
                    est_prev_aumid.clear();
                    last_art_key.clear();
                    cached_art = None;
                    cached_amb = None;
                    sink.send(AppEvent::MediaUpdated(MediaSnapshot {
                        has_session: false,
                        session_count: count,
                        ..Default::default()
                    }));
                    continue;
                };

                let playing = s
                    .GetPlaybackInfo()
                    .ok()
                    .and_then(|i| i.PlaybackStatus().ok())
                    .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                    .unwrap_or(false);

                if playing != last_playing && tl_local_pos >= 0.0 {
                    if last_playing {
                        tl_local_pos += tl_local_at.elapsed().as_secs_f64();
                    }
                    tl_local_at = Instant::now();
                }
                last_playing = playing;

                let raw_aumid = s
                    .SourceAppUserModelId()
                    .map(|h| h.to_string())
                    .unwrap_or_default();
                let source_name = resolve_source_name(&raw_aumid, &aumid_map.lock().unwrap());

                let mut title = String::new();
                let mut artist = String::new();
                if let Ok(op) = s.TryGetMediaPropertiesAsync() {
                    if let Ok(props) = op.get() {
                        title = props.Title().map(|h| h.to_string()).unwrap_or_default();
                        artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();
                        let art_key = format!("{}|{}|{}", raw_aumid, title, artist);
                        if art_key != last_art_key {
                            last_art_key = art_key;
                            cached_art = None;
                            cached_amb = None;
                            cached_col = Color::WHITE;
                            if let Ok(thumb_ref) = props.Thumbnail() {
                                if let Ok(ras) = thumb_ref.OpenReadAsync().and_then(|o| o.get()) {
                                    let sz = ras.Size().unwrap_or(0).min(8 * 1024 * 1024) as u32;
                                    if sz > 0 {
                                        if let Ok(inp) = ras.GetInputStreamAt(0) {
                                            if let Ok(rd) = DataReader::CreateDataReader(&inp) {
                                                if let Ok(got) =
                                                    rd.LoadAsync(sz).and_then(|o| o.get())
                                                {
                                                    let mut bytes = vec![0u8; got as usize];
                                                    if rd.ReadBytes(&mut bytes).is_ok() {
                                                        if let Some(bgra) =
                                                            BgraImage::from_bytes(&bytes, Some(220))
                                                        {
                                                            cached_col = bgra.art_accent();
                                                            cached_amb =
                                                                Some(Arc::new(bgra.blurred(18)));
                                                            cached_art = Some(Arc::new(bgra));
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                let track_id = format!("{}\x01{}", title, artist);
                if track_id != tl_known_track {
                    // A track we watched begin (not the one already playing when we started) can be
                    // timed locally until the app reports a timeline of its own.
                    // (only when the same player moved on, or a player just started; switching to
                    // another player that is mid-song would otherwise count from 0)
                    est_from_start = !first_snapshot
                        && !title.is_empty()
                        && (est_prev_aumid.is_empty() || est_prev_aumid == raw_aumid);
                    est_accum = 0.0;
                    est_since = None;
                    tl_known_track = track_id;
                    tl_known_end = 0.0;
                    tl_local_pos = -1.0;
                }
                first_snapshot = false;
                est_prev_aumid = raw_aumid.clone();
                match (playing, est_since) {
                    (true, None) => est_since = Some(Instant::now()),
                    (false, Some(since)) => {
                        est_accum += since.elapsed().as_secs_f64();
                        est_since = None;
                    }
                    _ => {}
                }

                let rate = s
                    .GetPlaybackInfo()
                    .ok()
                    .and_then(|i| i.PlaybackRate().ok())
                    .and_then(|r| r.Value().ok())
                    .filter(|r| *r > 0.05 && *r < 8.0)
                    .unwrap_or(1.0);

                let mut duration_secs = 0.0;
                let mut position_secs = 0.0;
                let mut position_estimated = false;
                if let Ok(tl) = s.GetTimelineProperties() {
                    let st = tl.StartTime().ok().map(|t| t.Duration).unwrap_or(0);
                    let en = tl.EndTime().ok().map(|t| t.Duration).unwrap_or(0);
                    let ps = tl.Position().ok().map(|t| t.Duration).unwrap_or(0);
                    let rep_end = ((en - st) as f64 / 10_000_000.0).max(0.0);
                    let mut rep_pos = ((ps - st) as f64 / 10_000_000.0).max(0.0);
                    // The reported position is a snapshot taken at LastUpdatedTime. Browsers only
                    // refresh it on play / pause / seek, so carry it forward to now while playing
                    // (what the Windows media flyout does); otherwise the bar sat frozen.
                    if playing && rep_end > 1.0 {
                        let updated = tl.LastUpdatedTime().ok().map(|t| t.UniversalTime).unwrap_or(0);
                        if updated > 0 {
                            let age = (now_universal_ticks() - updated) as f64 / 10_000_000.0;
                            if age > 0.0 && age < 86_400.0 {
                                rep_pos += age * rate;
                            }
                        }
                    }

                    if rep_end > 1.0 && (tl_local_pos < 0.0 || tl_local_at.elapsed().as_millis() > 1200)
                    {
                        tl_known_end = rep_end;
                        tl_local_pos = -1.0;
                        duration_secs = rep_end;
                        position_secs = rep_pos.clamp(0.0, rep_end);
                    } else if tl_known_end > 1.0 && tl_local_pos >= 0.0 {
                        duration_secs = tl_known_end;
                        let extra = if playing {
                            tl_local_at.elapsed().as_secs_f64()
                        } else {
                            0.0
                        };
                        position_secs = (tl_local_pos + extra).clamp(0.0, tl_known_end);
                    }
                }
                // No timeline from the app (yet): fall back to our own count for a track we saw start.
                if duration_secs <= 0.5 && est_from_start {
                    position_secs = est_accum
                        + est_since.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
                    position_estimated = true;
                }

                sink.send(AppEvent::MediaUpdated(MediaSnapshot {
                    has_session: true,
                    session_count: count,
                    has_media: !title.is_empty(),
                    playing,
                    title,
                    artist,
                    source_name,
                    art: cached_art.clone(),
                    ambient_art: cached_amb.clone(),
                    art_color: cached_col,
                    duration_secs,
                    position_secs,
                    position_estimated,
                    timeline_at: Instant::now(),
                }));
            }
        });

        Self { cmd_tx, available }
    }

    pub fn is_available(&self) -> bool {
        self.available.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn play_pause(&self) {
        let _ = self.cmd_tx.send(MediaCmd::PlayPause);
    }

    pub fn prev(&self) {
        let _ = self.cmd_tx.send(MediaCmd::Prev);
    }

    pub fn next(&self) {
        let _ = self.cmd_tx.send(MediaCmd::Next);
    }

    pub fn seek(&self, frac: f64) {
        let _ = self.cmd_tx.send(MediaCmd::SeekFrac(frac));
    }

    pub fn cycle_session(&self) {
        let _ = self.cmd_tx.send(MediaCmd::CycleSession);
    }

    pub fn update_aumid_names(&self, map: HashMap<String, String>) {
        let _ = self.cmd_tx.send(MediaCmd::UpdateAumidMap(map));
    }
}

/// "Now" in WinRT DateTime ticks (100 ns since 1601-01-01 UTC), the clock `LastUpdatedTime` uses.
fn now_universal_ticks() -> i64 {
    let ft = unsafe { windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime() };
    ((ft.dwHighDateTime as i64) << 32) | ft.dwLowDateTime as i64
}

fn tap_media_vk(vk: u8) {
    unsafe {
        keybd_event(vk, 0, Default::default(), 0);
        keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Demo media for screenshots: `DI_DEBUG=1` plus `DI_DEMO_MEDIA` set. Real sessions are never read
/// then, so nothing from the machine's own media (titles, tabs, artwork) can end up in a picture.
fn demo_media_enabled() -> bool {
    crate::app_info::debug_enabled() && std::env::var_os("DI_DEMO_MEDIA").is_some()
}

/// A fictional track that keeps playing, with generated artwork (a sunset-like gradient).
/// `DI_DEMO_MEDIA=none`: nothing playing at all. `DI_DEMO_MEDIA_PAUSE=<file>`: the track is paused
/// while that file exists (to shoot what happens when the music stops).
fn run_demo_media(sink: &EventSink) {
    if std::env::var("DI_DEMO_MEDIA").map(|v| v.eq_ignore_ascii_case("none")).unwrap_or(false) {
        sink.send(AppEvent::MediaUpdated(MediaSnapshot::default()));
        loop {
            thread::sleep(Duration::from_secs(3600));
        }
    }
    let art = demo_artwork();
    let art_color = art.as_ref().map(|a| a.art_accent()).unwrap_or(Color::WHITE);
    let ambient = art.as_ref().map(|a| Arc::new(a.blurred(18)));
    let art = art.map(Arc::new);
    let pause_marker = std::env::var_os("DI_DEMO_MEDIA_PAUSE").map(std::path::PathBuf::from);
    let started = Instant::now();
    let duration = 214.0;
    loop {
        let position = (63.0 + started.elapsed().as_secs_f64()) % duration;
        let playing = !pause_marker.as_ref().is_some_and(|p| p.exists());
        sink.send(AppEvent::MediaUpdated(MediaSnapshot {
            has_session: true,
            session_count: 1,
            has_media: true,
            playing,
            title: "Midnight Avenue".to_string(),
            artist: "Neon Harbor".to_string(),
            source_name: "Spotify".to_string(),
            art: art.clone(),
            ambient_art: ambient.clone(),
            art_color,
            duration_secs: duration,
            position_secs: position,
            position_estimated: false,
            timeline_at: Instant::now(),
        }));
        thread::sleep(Duration::from_millis(500));
    }
}

fn demo_artwork() -> Option<BgraImage> {
    let (w, h) = (220u32, 220u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let stops = [(255.0f32, 146.0f32, 92.0f32), (222.0, 74.0, 150.0), (72.0, 58.0, 186.0)];
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / (w - 1) as f32;
            let fy = y as f32 / (h - 1) as f32;
            // diagonal sky: warm at the top left, deep violet at the bottom right
            let t = (fx * 0.45 + fy * 0.55).clamp(0.0, 1.0);
            let (a, b, k) = if t < 0.5 { (stops[0], stops[1], t * 2.0) } else { (stops[1], stops[2], (t - 0.5) * 2.0) };
            let mut c = [a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k];
            // a soft low sun
            let (dx, dy) = (fx - 0.62, fy - 0.58);
            let glow = (1.0 - (dx * dx + dy * dy).sqrt() / 0.24).clamp(0.0, 1.0).powf(1.7) * 0.9;
            for ch in c.iter_mut() {
                *ch += (255.0 - *ch) * glow;
            }
            // dark hills along the bottom
            if fy > 0.72 + 0.06 * (fx * 7.0).sin() {
                for ch in c.iter_mut() {
                    *ch *= 0.32;
                }
            }
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = c[0].round().clamp(0.0, 255.0) as u8;
            rgba[i + 1] = c[1].round().clamp(0.0, 255.0) as u8;
            rgba[i + 2] = c[2].round().clamp(0.0, 255.0) as u8;
            rgba[i + 3] = 255;
        }
    }
    BgraImage::from_rgba8(w, h, &rgba)
}

pub fn resolve_source_name(raw: &str, aumid_map: &HashMap<String, String>) -> String {
    if !raw.is_empty() {
        if let Some(nice) = aumid_map.get(&raw.to_ascii_lowercase()) {
            if !nice.is_empty() {
                return nice.clone();
            }
        }
    }
    let mut id = raw.to_string();
    if let Some(idx) = id.rfind('!') {
        id = id[idx + 1..].to_string();
    }
    if id.to_ascii_lowercase().ends_with(".exe") {
        id.truncate(id.len() - 4);
    }
    if let Some(idx) = id.find('_') {
        id.truncate(idx);
    }
    if let Some(idx) = id.rfind('.') {
        id = id[idx + 1..].to_string();
    }
    let is_hex12 = id.len() >= 12 && id.chars().all(|c| c.is_ascii_hexdigit());
    if id.is_empty() || is_hex12 {
        return "Media".to_string();
    }
    if id.eq_ignore_ascii_case("chrome") {
        return "Chrome".to_string();
    }
    if id.eq_ignore_ascii_case("msedge") {
        return "Edge".to_string();
    }
    let mut chars = id.chars();
    match chars.next() {
        Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
        None => "Media".to_string(),
    }
}
