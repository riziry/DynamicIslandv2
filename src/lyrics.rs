// Synced lyrics for the Media page, from LRCLIB (lrclib.net: free, open, no account or key).
// Opt-in (Settings → Media → Lyrics): nothing is sent until it's turned on, and then only the
// song's title, artist and length.
use crate::app_info::{http_agent_builder, USER_AGENT};
use serde_json::Value;
use std::sync::OnceLock;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct LyricLine {
    /// seconds from the start of the song
    pub t: f64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Lyrics {
    /// time-stamped lines, sorted by time
    Synced(Vec<LyricLine>),
    /// the words without timing (shown as a scrollable block)
    Plain(String),
    Instrumental,
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        http_agent_builder()
            .timeout_connect(Duration::from_secs(8))
            .timeout(Duration::from_secs(15))
            .user_agent(USER_AGENT)
            .build()
    })
}

fn get_json(url: &str) -> Result<Value, String> {
    agent()
        .get(url)
        .set("Lrclib-Client", USER_AGENT)
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("lyrics service answered {}", code),
            ureq::Error::Transport(_) => "no connection to the lyrics service".to_string(),
        })?
        .into_json::<Value>()
        .map_err(|_| "unreadable lyrics data".to_string())
}

/// `[mm:ss.xx]` (also `[m:ss]`, `[mm:ss:xx]`, `[mm:ss.xxx]`) → seconds
fn parse_stamp(s: &str) -> Option<f64> {
    let (m, rest) = s.split_once(':')?;
    let m: f64 = m.trim().parse().ok()?;
    // "ss.xx" or "ss:xx"
    let rest = rest.trim().replacen(':', ".", 1);
    let sec: f64 = rest.parse().ok()?;
    if !(0.0..60.0 + 1e-9).contains(&sec) || m < 0.0 {
        return None;
    }
    Some(m * 60.0 + sec)
}

/// LRC text → lines sorted by time. A line may carry several stamps (`[00:12.00][01:30.00]chorus`);
/// tags like `[ar:…]` / `[offset:+250]` are metadata (offset is applied). Empty lines are kept as
/// pauses ("" text) so the highlight leaves the last sung line during an instrumental gap.
pub fn parse_lrc(src: &str) -> Vec<LyricLine> {
    let mut offset = 0.0;
    let mut out: Vec<LyricLine> = Vec::new();
    for raw in src.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(after) = rest.strip_prefix('[') {
            let Some(end) = after.find(']') else { break };
            let tag = &after[..end];
            if let Some(t) = parse_stamp(tag) {
                stamps.push(t);
            } else if let Some(v) = tag.strip_prefix("offset:") {
                // positive offset = lyrics come earlier (milliseconds)
                if let Ok(ms) = v.trim().parse::<f64>() {
                    offset = ms / 1000.0;
                }
            }
            rest = after[end + 1..].trim_start();
        }
        let text = rest.trim().to_string();
        for t in stamps {
            out.push(LyricLine {
                t: (t - offset).max(0.0),
                text: text.clone(),
            });
        }
    }
    out.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
    // a run of empty lines is one pause; a leading pause says nothing
    out.dedup_by(|b, a| a.text.is_empty() && b.text.is_empty());
    while out.first().is_some_and(|l| l.text.is_empty()) {
        out.remove(0);
    }
    out
}

/// Players add noise to titles that lyric databases don't have: "(Official Video)", "[4K]",
/// "(Lyrics)", "- Remastered 2011". Strip it so the search matches.
pub fn clean_title(title: &str) -> String {
    const NOISE: &[&str] = &[
        "official", "video", "audio", "lyric", "lyrics", "visualizer", "visualiser", "remaster",
        "remastered", "hd", "hq", "4k", "mv", "m/v", "live", "explicit", "clean", "color coded",
    ];
    static BRACKETS: OnceLock<regex::Regex> = OnceLock::new();
    let re = BRACKETS.get_or_init(|| {
        regex::Regex::new(r"\([^()]*\)|\[[^\[\]]*\]|【[^【】]*】").expect("bracket regex")
    });
    // drop bracketed parts that are noise; keep the rest ("(feat. X)", "(Acoustic)")
    let mut s = re
        .replace_all(title, |c: &regex::Captures| {
            let inner = c[0].to_lowercase();
            if NOISE.iter().any(|n| inner.contains(n)) {
                " ".to_string()
            } else {
                c[0].to_string()
            }
        })
        .into_owned();
    // "Song - Remastered 2009"
    if let Some(i) = s.to_lowercase().rfind(" - ") {
        let tail = s[i + 3..].to_lowercase();
        if NOISE.iter().any(|n| tail.contains(n)) {
            s.truncate(i);
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// YouTube music channels: "Artist - Topic", "ArtistVEVO"
fn clean_artist(artist: &str) -> String {
    let a = artist.trim();
    let a = a.strip_suffix(" - Topic").unwrap_or(a);
    let a = a.strip_suffix("VEVO").unwrap_or(a);
    a.trim().to_string()
}

/// What to ask for: (artist, title) pairs, best guess first. A video titled "Artist - Song" on some
/// uploader's channel also tries the artist from the title.
pub fn candidates(title: &str, artist: &str) -> Vec<(String, String)> {
    let t = clean_title(title);
    let a = clean_artist(artist);
    let mut out = Vec::new();
    if let Some((left, right)) = t.split_once(" - ") {
        let (left, right) = (left.trim(), right.trim());
        if !left.is_empty() && !right.is_empty() {
            out.push((left.to_string(), right.to_string()));
        }
    }
    if !t.is_empty() {
        out.insert(if a.is_empty() { out.len() } else { 0 }, (a, t));
    }
    out.dedup();
    out
}

fn from_record(r: &Value) -> Option<Lyrics> {
    if r["instrumental"].as_bool() == Some(true) {
        return Some(Lyrics::Instrumental);
    }
    if let Some(s) = r["syncedLyrics"].as_str() {
        let lines = parse_lrc(s);
        if lines.iter().any(|l| !l.text.is_empty()) {
            return Some(Lyrics::Synced(lines));
        }
    }
    r["plainLyrics"]
        .as_str()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .map(|p| Lyrics::Plain(p.to_string()))
}

/// Best record of a search: synced over plain, then the length closest to the song's.
fn pick<'a>(results: &'a [Value], duration: f64) -> Option<&'a Value> {
    let score = |r: &Value| {
        let synced = r["syncedLyrics"].as_str().is_some_and(|s| !s.trim().is_empty());
        let has_any = synced
            || r["plainLyrics"].as_str().is_some_and(|s| !s.trim().is_empty())
            || r["instrumental"].as_bool() == Some(true);
        let d = r["duration"].as_f64().unwrap_or(0.0);
        let off = if duration > 1.0 && d > 0.0 {
            (d - duration).abs()
        } else {
            0.0
        };
        // a different cut of the song (radio edit, live) is worse than plain words of this one
        let wrong_len = duration > 1.0 && d > 0.0 && off > 8.0;
        (has_any, !wrong_len, synced, -(off as i64))
    };
    results
        .iter()
        .filter(|r| score(r).0)
        .max_by_key(|r| score(r))
}

/// Looks the song up. `Ok(None)` = LRCLIB has no lyrics for it.
pub fn fetch(title: &str, artist: &str, duration: f64) -> Result<Option<Lyrics>, String> {
    let mut last_err = None;
    for (a, t) in candidates(title, artist) {
        let mut url = format!(
            "https://lrclib.net/api/search?track_name={}",
            urlencoding::encode(&t)
        );
        if !a.is_empty() {
            url.push_str(&format!("&artist_name={}", urlencoding::encode(&a)));
        }
        match get_json(&url) {
            Ok(v) => {
                let results = v.as_array().cloned().unwrap_or_default();
                if let Some(l) = pick(&results, duration).and_then(from_record) {
                    return Ok(Some(l));
                }
            }
            Err(e) => last_err = Some(e),
        }
    }
    match last_err {
        Some(e) => Err(e),
        None => Ok(None),
    }
}

/// Index of the line being sung at `pos` seconds (None before the first line).
pub fn line_at(lines: &[LyricLine], pos: f64) -> Option<usize> {
    let n = lines.partition_point(|l| l.t <= pos);
    n.checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_with_metadata_multi_stamps_and_offset() {
        let src = "[ar:Someone]\n[ti:Song]\n[00:12.50]Hello\n[00:05.00][00:20.00]Chorus\n[00:30.00]\n[00:31.00]\n[01:02:25]End";
        let l = parse_lrc(src);
        let times: Vec<f64> = l.iter().map(|x| x.t).collect();
        assert_eq!(times, vec![5.0, 12.5, 20.0, 30.0, 62.25]);
        assert_eq!(l[0].text, "Chorus");
        assert_eq!(l[3].text, "");
        assert_eq!(l[4].text, "End");

        let off = parse_lrc("[offset:+500]\n[00:10.00]a\n[00:00.20]b");
        assert_eq!(off[0].t, 0.0);
        assert_eq!(off[1].t, 9.5);
    }

    #[test]
    fn leading_pauses_are_dropped() {
        let l = parse_lrc("[00:00.00]\n[00:03.00]first");
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].text, "first");
    }

    #[test]
    fn line_lookup() {
        let l = parse_lrc("[00:05.00]a\n[00:10.00]b\n[00:15.00]c");
        assert_eq!(line_at(&l, 0.0), None);
        assert_eq!(line_at(&l, 5.0), Some(0));
        assert_eq!(line_at(&l, 12.0), Some(1));
        assert_eq!(line_at(&l, 999.0), Some(2));
    }

    #[test]
    fn titles_lose_video_noise_but_keep_real_parts() {
        assert_eq!(clean_title("Bohemian Rhapsody (Official Video)"), "Bohemian Rhapsody");
        assert_eq!(clean_title("Song [Official Music Video] [4K]"), "Song");
        assert_eq!(clean_title("Yesterday - Remastered 2009"), "Yesterday");
        assert_eq!(clean_title("Song (feat. Someone)"), "Song (feat. Someone)");
        assert_eq!(
            clean_title("Song (feat. Someone) (Lyric Video)"),
            "Song (feat. Someone)"
        );
        assert_eq!(clean_title("Plain"), "Plain");
    }

    #[test]
    fn candidates_try_the_artist_in_a_video_title() {
        let c = candidates("Queen - Bohemian Rhapsody (Official Video)", "Queen Official");
        assert_eq!(c[0], ("Queen Official".into(), "Queen - Bohemian Rhapsody".into()));
        assert_eq!(c[1], ("Queen".into(), "Bohemian Rhapsody".into()));
        let c = candidates("Blinding Lights", "The Weeknd - Topic");
        assert_eq!(c, vec![("The Weeknd".into(), "Blinding Lights".into())]);
    }

    #[test]
    fn pick_prefers_synced_and_the_right_length() {
        let rs: Vec<Value> = serde_json::from_str(
            r#"[
                {"duration": 200, "plainLyrics": "words", "syncedLyrics": null},
                {"duration": 260, "plainLyrics": "words", "syncedLyrics": "[00:01.00]x"},
                {"duration": 201, "plainLyrics": "words", "syncedLyrics": "[00:01.00]y"},
                {"duration": 200, "plainLyrics": null, "syncedLyrics": null}
            ]"#,
        )
        .unwrap();
        let p = pick(&rs, 200.0).unwrap();
        assert_eq!(p["duration"].as_f64(), Some(201.0));
        // length unknown: any synced one
        assert!(pick(&rs, 0.0).unwrap()["syncedLyrics"].is_string());
    }

    // talks to LRCLIB: `cargo test live_lyrics -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_lyrics() {
        let l = fetch("Bohemian Rhapsody", "Queen", 354.0).expect("fetch");
        match l {
            Some(Lyrics::Synced(lines)) => {
                println!("{} lines, first {:?}", lines.len(), lines.first());
                assert!(lines.len() > 20);
            }
            other => panic!("expected synced lyrics, got {:?}", other),
        }
    }
}
