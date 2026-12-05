//! Picking up where a song was after a restart, when the player reports no timeline.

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

pub(super) fn resume_path() -> std::path::PathBuf {
    crate::app_info::data_dir().join("media-resume.json")
}

pub(super) fn unix_ms() -> i64 {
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

pub(super) fn take_resume() -> Option<ResumePoint> {
    let path = resume_path();
    let bytes = std::fs::read(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    serde_json::from_slice(&bytes).ok()
}

/// The position a resume point gives now, if it is this song and recent enough to trust: it
/// assumes the song went on playing (or stayed paused) while the island was away.
pub(super) fn resume_pos(r: &ResumePoint, title: &str, artist: &str, now_ms: i64) -> Option<f64> {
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

