//! Windows GlobalSystemMediaTransportControlsSessionManager (SMTC) integration.
//!
//! mod.rs runs the media thread (`MediaService`); clock.rs keeps the song's position honest,
//! resume.rs remembers it across restarts, demo.rs plays a fictional song for screenshots.

mod clock;
mod demo;
#[cfg(test)]
mod probes;
mod resume;

use clock::*;
use demo::*;
pub use resume::*;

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

            // Our own clock for the track that's on (see `PlayClock`), and which track that is
            let mut clock: Option<PlayClock> = None;
            // where the island left the song when it last quit (used once, for the first song)
            let mut resume = take_resume();
            let mut tl_known_track = String::new();

            // The player whose change events we listen to: (its id, the session, the handler tokens)
            let mut watched: Option<(
                String,
                GlobalSystemMediaTransportControlsSession,
                [windows::Foundation::EventRegistrationToken; 3],
            )> = None;

            // A track we watched begin can be timed from its start even before the player reports
            // a timeline (not one already playing when we started, or another player's mid-song)
            let mut first_snapshot = true;
            let mut est_from_start = false;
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
                // Wait for a command, a change event from the player, or the 0.9 s poll. A burst of
                // events (a pause changes playback info and the timeline at once) is taken together,
                // and every command that came with it is carried out (a drain used to drop them).
                let mut cmds: Vec<MediaCmd> = Vec::new();
                match cmd_rx.recv_timeout(Duration::from_millis(900)) {
                    Ok(c) => {
                        if matches!(c, MediaCmd::Refresh) {
                            thread::sleep(Duration::from_millis(30));
                        }
                        cmds.push(c);
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
                while let Ok(c) = cmd_rx.try_recv() {
                    cmds.push(c);
                }

                for cmd in cmds {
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
                                        clock.as_ref().map_or(0.0, |c| c.dur)
                                    };
                                    if dur > 1.0 {
                                        if let Some(c) = clock.as_mut() {
                                            c.dur = dur;
                                            c.seek(frac * dur, Instant::now());
                                        }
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
                }

                // Snapshot current session
                let (ses, count) = pick_active(&mgr, &mut picked_aumid);
                let Some(s) = ses else {
                    if let Some((_, old, toks)) = watched.take() {
                        let _ = old.RemoveTimelinePropertiesChanged(toks[0]);
                        let _ = old.RemovePlaybackInfoChanged(toks[1]);
                        let _ = old.RemoveMediaPropertiesChanged(toks[2]);
                    }
                    // we have seen "nothing playing", so whatever starts next is seen from its start
                    first_snapshot = false;
                    tl_known_track.clear();
                    clock = None;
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

                let raw_aumid = s
                    .SourceAppUserModelId()
                    .map(|h| h.to_string())
                    .unwrap_or_default();

                // Hear about this player's changes as they happen (a pause, a seek, the next song)
                // instead of at the next poll up to 0.9 s later: until then the timeline would be
                // carried forward from before the change (lyrics ran on past a pause, or sat on
                // the old spot after a seek).
                if watched.as_ref().map(|w| w.0.as_str()) != Some(raw_aumid.as_str()) {
                    if let Some((_, old, toks)) = watched.take() {
                        let _ = old.RemoveTimelinePropertiesChanged(toks[0]);
                        let _ = old.RemovePlaybackInfoChanged(toks[1]);
                        let _ = old.RemoveMediaPropertiesChanged(toks[2]);
                    }
                    let subs = (
                        s.TimelinePropertiesChanged(&refresh_on(&refresh_tx)),
                        s.PlaybackInfoChanged(&refresh_on(&refresh_tx)),
                        s.MediaPropertiesChanged(&refresh_on(&refresh_tx)),
                    );
                    if let (Ok(a), Ok(b), Ok(c)) = subs {
                        watched = Some((raw_aumid.clone(), s.clone(), [a, b, c]));
                    }
                }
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
                    tl_known_track = track_id;
                    clock = None;
                }
                first_snapshot = false;
                est_prev_aumid = raw_aumid.clone();

                let rate = s
                    .GetPlaybackInfo()
                    .ok()
                    .and_then(|i| i.PlaybackRate().ok())
                    .and_then(|r| r.Value().ok())
                    .filter(|r| *r > 0.05 && *r < 8.0)
                    .unwrap_or(1.0);

                // What the player says about its timeline now. The reported position is a snapshot
                // taken at LastUpdatedTime (browsers send one only on play / pause / seek), so
                // it's carried forward to now while playing, as the Windows media flyout does.
                let now_i = Instant::now();
                let mut report = Report::Blank;
                if let Ok(tl) = s.GetTimelineProperties() {
                    let st = tl.StartTime().ok().map(|t| t.Duration).unwrap_or(0);
                    let en = tl.EndTime().ok().map(|t| t.Duration).unwrap_or(0);
                    let ps = tl.Position().ok().map(|t| t.Duration).unwrap_or(0);
                    let rep_end = ((en - st) as f64 / 10_000_000.0).max(0.0);
                    if rep_end > 1.0 {
                        let mut rep_pos = ((ps - st) as f64 / 10_000_000.0).max(0.0);
                        let updated = tl.LastUpdatedTime().ok().map(|t| t.UniversalTime).unwrap_or(0);
                        let age = if updated > 0 {
                            (now_universal_ticks() - updated) as f64 / 10_000_000.0
                        } else {
                            f64::INFINITY
                        };
                        if playing && age > 0.0 && age < 86_400.0 {
                            rep_pos += age * rate;
                        }
                        report = Report::Timeline {
                            raw: ps - st,
                            pos: rep_pos.min(rep_end),
                            dur: rep_end,
                            fresh: age < 1.5,
                        };
                    }
                }
                // Where the song was when the island last quit: only for the first song we see
                let resume_now = if title.is_empty() { None } else { resume.take() };
                // Our clock takes it or not (see `PlayClock`). A new track's clock starts from the
                // first timeline it reports, or from zero when we saw it start and it reports none,
                // or, right after a restart, from where the island left it.
                match clock.as_mut() {
                    Some(c) => c.step(now_i, playing, rate, report),
                    None => match report {
                        // the previous song's last report, still up as the next one begins
                        Report::Timeline { pos, dur, .. } if pos >= dur - 2.0 => {
                            if est_from_start {
                                clock = Some(PlayClock::stopwatch(now_i, playing));
                            }
                        }
                        Report::Timeline { .. } => {
                            let mut c = PlayClock::stopwatch(now_i, playing);
                            c.step(now_i, playing, rate, report);
                            clock = Some(c);
                        }
                        Report::Blank => {
                            let resumed = resume_now
                                .as_ref()
                                .and_then(|r| resume_pos(r, &title, &artist, unix_ms()).map(|p| (p, r.dur)));
                            if let Some((pos, dur)) = resumed {
                                crate::app_info::log_trace(&format!(
                                    "media: no timeline from the player; carrying on from {:.1} s (where the island left it)",
                                    pos
                                ));
                                // not `reported`: the player's first real report replaces it
                                let mut c = PlayClock::stopwatch(now_i, playing);
                                c.pos = pos;
                                c.dur = dur;
                                clock = Some(c);
                            } else if est_from_start {
                                clock = Some(PlayClock::stopwatch(now_i, playing));
                            }
                        }
                    },
                }
                let (duration_secs, position_secs, position_estimated) = match &clock {
                    Some(c) => (c.dur, c.pos_at(now_i), !c.reported),
                    None => (0.0, 0.0, false),
                };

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
                    timeline_at: now_i,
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

/// A player event handler that asks the media thread for a fresh snapshot.
fn refresh_on<T, A>(tx: &std::sync::mpsc::Sender<MediaCmd>) -> TypedEventHandler<T, A>
where
    T: windows::core::RuntimeType + 'static,
    A: windows::core::RuntimeType + 'static,
{
    let tx = tx.clone();
    TypedEventHandler::new(move |_, _| {
        let _ = tx.send(MediaCmd::Refresh);
        Ok(())
    })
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

