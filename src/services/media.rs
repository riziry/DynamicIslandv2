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

/// Where the song was when the island last quit. A restart in the middle of a song (a rebuild,
/// an update) carries on from there while the player reports no timeline (Firefox / YouTube
/// Music can go a minute or more without one); any real report from the player replaces it.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct ResumePoint {
    pub title: String,
    pub artist: String,
    pub pos: f64,
    pub dur: f64,
    pub playing: bool,
    /// wall clock, ms since the Unix epoch
    pub at_ms: i64,
}

fn resume_path() -> std::path::PathBuf {
    crate::app_info::data_dir().join("media-resume.json")
}

fn unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Written on quit (one small file in the data folder, read and removed at the next start).
pub fn save_resume(title: &str, artist: &str, pos: f64, dur: f64, playing: bool) {
    let p = ResumePoint {
        title: title.to_string(),
        artist: artist.to_string(),
        pos,
        dur,
        playing,
        at_ms: unix_ms(),
    };
    if let Ok(bytes) = serde_json::to_vec(&p) {
        let _ = std::fs::write(resume_path(), bytes);
    }
}

fn take_resume() -> Option<ResumePoint> {
    let path = resume_path();
    let bytes = std::fs::read(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    serde_json::from_slice(&bytes).ok()
}

/// The position a resume point gives now, if it is this song and recent enough to trust: it
/// assumes the song went on playing (or stayed paused) while the island was away.
fn resume_pos(r: &ResumePoint, title: &str, artist: &str, now_ms: i64) -> Option<f64> {
    if r.title != title || r.artist != artist || title.is_empty() {
        return None;
    }
    let away = (now_ms - r.at_ms) as f64 / 1000.0;
    if !(0.0..=600.0).contains(&away) {
        return None;
    }
    let pos = r.pos + if r.playing { away } else { 0.0 };
    (r.dur <= 1.0 || pos < r.dur - 1.0).then_some(pos.max(0.0))
}

/// What the player said about its timeline in one snapshot.
#[derive(Clone, Copy, Debug)]
enum Report {
    /// no timeline (all zeros): Firefox / YouTube Music sends these mid-song, for a minute or more
    Blank,
    Timeline {
        /// the reported position as sent (re-sends of an old position repeat it exactly)
        raw: i64,
        /// that position carried forward to now
        pos: f64,
        dur: f64,
        /// sent within the last moment (not an old report we're only now looking at)
        fresh: bool,
    },
}

/// The island's own clock for the track that's on. A player's reports aren't always to be
/// believed: Firefox (YouTube Music) sometimes drops to a blank timeline mid-song for a minute or
/// more, and re-sends an old position stamped as new (seconds behind, in bursts, each followed by
/// a blank). Measured against YouTube Music's own clock, its reports at a song's start, a pause,
/// a resume or a seek are right to a few hundredths of a second. So the clock runs on its own
/// between reports and takes one only when it is plausible:
/// - blanks never move it;
/// - a report that agrees, or is ahead (a seek; a re-send is always behind), is taken;
/// - a fresh report that comes with a pause or a resume is taken;
/// - a report far behind (8 s and more) and fresh is a seek back, and is taken;
/// - a report a few seconds behind is a re-send unless no blank follows it within 0.4 s (then the
///   player really did stall, and it's taken); a position already reported is never taken again.
#[derive(Clone, Debug)]
struct PlayClock {
    pos: f64,
    at: Instant,
    playing: bool,
    rate: f64,
    dur: f64,
    /// anchored by a report (not only our own stopwatch from the track's start)
    reported: bool,
    seen: Vec<i64>,
    /// a report behind the clock, waiting to see whether a blank follows it: (pos then, when)
    pending: Option<(f64, Instant)>,
    /// after our own seek the player's reports catch up: ignore them briefly
    hold_until: Option<Instant>,
}

impl PlayClock {
    fn stopwatch(now: Instant, playing: bool) -> Self {
        Self {
            pos: 0.0,
            at: now,
            playing,
            rate: 1.0,
            dur: 0.0,
            reported: false,
            seen: Vec::new(),
            pending: None,
            hold_until: None,
        }
    }

    fn pos_at(&self, now: Instant) -> f64 {
        let run = if self.playing {
            now.saturating_duration_since(self.at).as_secs_f64() * self.rate
        } else {
            0.0
        };
        let p = (self.pos + run).max(0.0);
        if self.dur > 1.0 {
            p.min(self.dur)
        } else {
            p
        }
    }

    /// Moves to `pos` now (our own seek), and lets the player catch up before believing it again.
    fn seek(&mut self, pos: f64, now: Instant) {
        self.pos = pos;
        self.at = now;
        self.reported = true;
        self.pending = None;
        self.hold_until = Some(now + Duration::from_millis(1200));
    }

    fn step(&mut self, now: Instant, playing: bool, rate: f64, report: Report) {
        let cur = self.pos_at(now);
        let status_changed = playing != self.playing;
        self.pos = cur;
        self.at = now;
        self.playing = playing;
        self.rate = rate;
        match report {
            Report::Blank => {
                // the blank that ends a burst of re-sends: what waited before it was one of them
                self.pending = None;
            }
            Report::Timeline { raw, pos, dur, fresh } => {
                if dur > 1.0 {
                    self.dur = dur;
                }
                let repeat = self.seen.contains(&raw);
                if !repeat {
                    self.seen.push(raw);
                    if self.seen.len() > 32 {
                        self.seen.remove(0);
                    }
                }
                if self.hold_until.is_some_and(|h| now < h) {
                    return;
                }
                let d = pos - cur;
                let take = (status_changed && fresh)
                    || !self.reported
                    || (d >= -0.75 && !(repeat && d > 0.75))
                    || (d < -8.0 && fresh && !repeat);
                if take {
                    self.pos = pos;
                    self.reported = true;
                    self.pending = None;
                } else if fresh && !repeat && d < -0.75 && self.pending.is_none() {
                    self.pending = Some((pos, now));
                }
            }
        }
        if let Some((p, at)) = self.pending {
            if now.saturating_duration_since(at) >= Duration::from_millis(400) {
                let run = if playing {
                    now.saturating_duration_since(at).as_secs_f64() * rate
                } else {
                    0.0
                };
                self.pos = p + run;
                self.pending = None;
            }
        }
    }
}

#[cfg(test)]
mod clock_tests {
    use super::*;

    fn tl(raw_secs: f64, pos: f64, fresh: bool) -> Report {
        Report::Timeline { raw: (raw_secs * 1e7) as i64, pos, dur: 240.0, fresh }
    }

    #[test]
    fn blanks_mid_song_dont_move_the_clock() {
        let t0 = Instant::now();
        let mut c = PlayClock::stopwatch(t0, true);
        c.step(t0, true, 1.0, tl(0.0, 0.0, true));
        let t1 = t0 + Duration::from_secs(50);
        c.step(t1, true, 1.0, Report::Blank);
        assert!((c.pos_at(t1) - 50.0).abs() < 1e-6);
        assert_eq!(c.dur, 240.0);
    }

    #[test]
    fn resent_old_positions_are_ignored() {
        // the 11:39 burst: 49.85 sent three times over 5 s, each followed by a blank
        let t0 = Instant::now();
        let mut c = PlayClock::stopwatch(t0, true);
        c.step(t0, true, 1.0, tl(41.0, 41.0, true));
        let at = |s: f64| t0 + Duration::from_secs_f64(s);
        c.step(at(10.0), true, 1.0, tl(49.85, 49.85, true)); // 1.15 s behind: waits
        c.step(at(10.1), true, 1.0, Report::Blank); // the blank: it was a re-send
        c.step(at(11.6), true, 1.0, tl(49.85, 49.85, true)); // repeat
        c.step(at(11.7), true, 1.0, Report::Blank);
        c.step(at(15.2), true, 1.0, tl(49.85, 49.85, true));
        c.step(at(15.3), true, 1.0, Report::Blank);
        c.step(at(16.0), true, 1.0, Report::Blank);
        assert!((c.pos_at(at(16.0)) - 57.0).abs() < 1e-6, "{}", c.pos_at(at(16.0)));
    }

    #[test]
    fn a_real_stall_is_taken_when_no_blank_follows() {
        let t0 = Instant::now();
        let at = |s: f64| t0 + Duration::from_secs_f64(s);
        let mut c = PlayClock::stopwatch(t0, true);
        c.step(t0, true, 1.0, tl(10.0, 10.0, true));
        // the player buffered for 2 s: at 20 s it reports 28
        c.step(at(20.0), true, 1.0, tl(28.0, 28.0, true));
        assert!((c.pos_at(at(20.0)) - 30.0).abs() < 1e-6); // still ours while it waits
        c.step(at(20.5), true, 1.0, tl(28.0, 28.5, false));
        assert!((c.pos_at(at(20.5)) - 28.5).abs() < 1e-6, "{}", c.pos_at(at(20.5)));
    }

    #[test]
    fn seeks_pauses_and_resumes_are_followed() {
        let t0 = Instant::now();
        let at = |s: f64| t0 + Duration::from_secs_f64(s);
        let mut c = PlayClock::stopwatch(t0, true);
        c.step(t0, true, 1.0, tl(5.0, 5.0, true));
        // forward seek
        c.step(at(2.0), true, 1.0, tl(90.0, 90.0, true));
        assert!((c.pos_at(at(2.0)) - 90.0).abs() < 1e-6);
        // seek back far
        c.step(at(3.0), true, 1.0, tl(20.0, 20.0, true));
        assert!((c.pos_at(at(3.0)) - 20.0).abs() < 1e-6);
        // pause: the clock stops, the paused position is taken
        c.step(at(10.0), false, 1.0, tl(26.9, 26.9, true));
        assert!((c.pos_at(at(60.0)) - 26.9).abs() < 1e-6);
        // resume
        c.step(at(60.0), true, 1.0, tl(26.95, 26.95, true));
        assert!((c.pos_at(at(64.0)) - 30.95).abs() < 1e-6);
    }

    #[test]
    fn an_old_report_seen_at_a_pause_doesnt_rewind() {
        // the pause arrives before the timeline catches up: the timeline is still the song's
        // start, 60 s old; then the real paused position comes
        let t0 = Instant::now();
        let at = |s: f64| t0 + Duration::from_secs_f64(s);
        let mut c = PlayClock::stopwatch(t0, true);
        c.step(t0, true, 1.0, tl(0.0, 0.0, true));
        c.step(at(60.0), false, 1.0, tl(0.0, 0.0, false));
        assert!((c.pos_at(at(60.0)) - 60.0).abs() < 1e-6);
        c.step(at(60.05), false, 1.0, tl(60.02, 60.02, true));
        assert!((c.pos_at(at(61.0)) - 60.02).abs() < 1e-6);
    }

    #[test]
    fn a_restart_carries_on_from_where_the_song_was() {
        let r = ResumePoint {
            title: "Song".into(),
            artist: "Band".into(),
            pos: 100.0,
            dur: 240.0,
            playing: true,
            at_ms: 1_000_000,
        };
        // 25 s later, same song: it went on playing
        assert_eq!(resume_pos(&r, "Song", "Band", 1_025_000), Some(125.0));
        // another song, too long ago, or past its end: no
        assert_eq!(resume_pos(&r, "Other", "Band", 1_025_000), None);
        assert_eq!(resume_pos(&r, "Song", "Band", 1_000_000 + 700_000), None);
        assert_eq!(resume_pos(&r, "Song", "Band", 1_000_000 + 150_000), None);
        // it was paused: it stays where it was
        let paused = ResumePoint { playing: false, ..r };
        assert_eq!(resume_pos(&paused, "Song", "Band", 1_300_000), Some(100.0));
    }

    #[test]
    fn our_own_seek_isnt_undone_by_late_reports() {
        let t0 = Instant::now();
        let at = |s: f64| t0 + Duration::from_secs_f64(s);
        let mut c = PlayClock::stopwatch(t0, true);
        c.step(t0, true, 1.0, tl(30.0, 30.0, true));
        c.seek(120.0, at(1.0));
        c.step(at(1.2), true, 1.0, tl(31.2, 31.2, true)); // the old position, before the player moved
        assert!((c.pos_at(at(1.2)) - 120.2).abs() < 1e-6);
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

// Live checks against whatever is playing on this PC. All ignored; run one with
// `cargo test --bin DynamicIsland <name> -- --ignored --nocapture` (PROBE_SECS sets how long).
// They found the Firefox / YouTube Music timeline quirks `PlayClock` deals with (2026-12-05).
#[cfg(test)]
mod probes {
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
}
