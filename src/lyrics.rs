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

/// Words that mark the parts of a video or release title that aren't the song's name:
/// "(Official Video)", "[4K]", "| Visualizer", "(From "X" Movie)", "- Remastered 2009", and the
/// Indonesian ones ("(Lirik)", "(Video Klip Resmi)", "(Dari Film X)").
const NOISE: &[&str] = &[
    "official", "video", "audio", "lyric", "lyrics", "visualizer", "visualiser", "remaster",
    "remastered", "hd", "hq", "4k", "mv", "live", "explicit", "clean", "color", "coded", "from",
    "ost", "soundtrack", "movie", "film", "theme", "version", "edit", "radio", "mono", "stereo",
    "single", "lirik", "klip", "resmi", "dari",
];
/// A bracket that starts with one of these is a credit, not part of the name ("(feat. X)").
const CREDIT: &[&str] = &["feat", "ft", "featuring", "prod", "with"];

/// Lowercase words (letters and digits; anything else separates them).
fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

fn all_noise(ws: &[String]) -> bool {
    !ws.is_empty()
        && ws
            .iter()
            .all(|w| NOISE.contains(&w.as_str()) || w.chars().all(|c| c.is_ascii_digit()))
}

/// "Song feat. Someone" → "Song" (credits outside brackets)
fn strip_feat(s: &str) -> String {
    static FEAT: OnceLock<regex::Regex> = OnceLock::new();
    let re = FEAT.get_or_init(|| {
        regex::Regex::new(r"(?i)\s+(feat\.?|ft\.?|featuring)\s.*$").expect("feat regex")
    });
    re.replace(s.trim(), "").trim().to_string()
}

/// A video or release title cut down to its words: no " | …" tail, no bracketed noise or
/// credits, no " - Remastered 2009" tail. "Artist - Song" stays as it is (see `core_title`).
pub fn clean_title(title: &str) -> String {
    static BRACKETS: OnceLock<regex::Regex> = OnceLock::new();
    let re = BRACKETS.get_or_init(|| {
        regex::Regex::new(r"\([^()]*\)|\[[^\[\]]*\]|【[^【】]*】|（[^（）]*）").expect("bracket regex")
    });
    // "Song | Official Video", "Song ｜ Visualizer": what follows a bar is never the name
    let head = title.split(['|', '｜']).next().unwrap_or(title);
    let mut s = re
        .replace_all(head, |c: &regex::Captures| {
            let ws = words(&c[0]);
            let credit = ws.first().is_some_and(|w| CREDIT.contains(&w.as_str()));
            if credit || all_noise(&ws) || ws.iter().any(|w| NOISE.contains(&w.as_str())) || c[0].to_lowercase().contains("m/v") {
                " ".to_string()
            } else {
                c[0].to_string()
            }
        })
        .into_owned();
    // " - Remastered 2009", " - Live" (only when the tail is nothing but such words: in
    // "Band - Song (… Visualizer)" the tail is the song)
    while let Some(i) = s.rfind(" - ") {
        if all_noise(&words(&s[i + 3..])) {
            s.truncate(i);
        } else {
            break;
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// YouTube channel names: "Artist - Topic", "ArtistVEVO", "Artist Official"
fn clean_artist(artist: &str) -> String {
    let a = artist.trim();
    let a = a.strip_suffix(" - Topic").unwrap_or(a);
    let a = a.strip_suffix("VEVO").unwrap_or(a);
    let a = a
        .strip_suffix(" Official")
        .or_else(|| a.strip_suffix(" official"))
        .unwrap_or(a);
    a.trim().to_string()
}

/// Names that refer to the same artist: every word of the shorter one is in the longer one
/// ("Queen" / "Queen Official", "Hindia" / "Hindia & White Chorus").
fn same_artist(a: &str, b: &str) -> bool {
    let wa: Vec<String> = words(a).into_iter().filter(|w| !["the", "official", "topic", "vevo"].contains(&w.as_str())).collect();
    let wb: Vec<String> = words(b).into_iter().filter(|w| !["the", "official", "topic", "vevo"].contains(&w.as_str())).collect();
    if wa.is_empty() || wb.is_empty() {
        return false;
    }
    let (short, long) = if wa.len() <= wb.len() { (&wa, &wb) } else { (&wb, &wa) };
    short.iter().all(|w| long.contains(w))
}

/// The song's own name: cleaned, without the artist when the title is "Artist - Song", without
/// credits. Both what's playing and what LRCLIB has go through this before they're compared.
pub fn core_title(title: &str, artist: &str) -> String {
    let t = clean_title(title);
    let parts: Vec<&str> = t.split(" - ").map(str::trim).filter(|p| !p.is_empty()).collect();
    let name = match parts.as_slice() {
        [first, rest @ ..] if !rest.is_empty() && same_artist(first, artist) => rest.join(" - "),
        [first, last] if same_artist(last, artist) => first.to_string(),
        _ => t.clone(),
    };
    name.split(" - ").map(strip_feat).collect::<Vec<_>>().join(" - ")
}

/// Two names for the same song: mostly the same words.
fn same_song(a: &str, b: &str) -> bool {
    let wa = words(a);
    let wb = words(b);
    if wa.is_empty() || wb.is_empty() {
        return false;
    }
    if wa == wb {
        return true;
    }
    let inter = wa.iter().filter(|w| wb.contains(w)).count() as f64;
    let union = (wa.len() + wb.len()) as f64 - inter;
    inter / union >= 0.6
}

/// What to ask for: (artist, song) pairs, best guess first. A title still shaped "X - Y" after
/// cleaning (an uploader's channel, not the artist's) also tries X as the artist.
pub fn candidates(title: &str, artist: &str) -> Vec<(String, String)> {
    let a = clean_artist(artist);
    let core = core_title(title, &a);
    let mut out = Vec::new();
    if let Some((left, right)) = core.split_once(" - ") {
        out.push((strip_feat(left), strip_feat(right)));
        if !a.is_empty() {
            out.push((a.clone(), strip_feat(right)));
        }
    }
    out.push((a, core));
    out.retain(|(_, t)| !t.is_empty());
    out.dedup();
    out.truncate(3);
    out
}

/// A search result is only used when it is this song: the same name (after cleaning both) by an
/// artist that overlaps. LRCLIB's search is loose and also returns the artist's other songs.
fn record_matches(r: &Value, want_song: &str, want_artists: &[&str]) -> bool {
    let rt = r["trackName"].as_str().unwrap_or("");
    let ra = r["artistName"].as_str().unwrap_or("");
    let song_ok = std::iter::once(ra)
        .chain(want_artists.iter().copied())
        .any(|a| same_song(&core_title(rt, a), want_song));
    let named: Vec<&&str> = want_artists.iter().filter(|a| !a.trim().is_empty()).collect();
    let artist_ok = named.is_empty()
        || named.iter().any(|a| {
            let wa = words(a);
            words(ra).iter().any(|w| w.chars().count() > 1 && wa.contains(w)) || same_artist(ra, a)
        });
    song_ok && artist_ok
}

fn synced_of(r: &Value) -> Option<Vec<LyricLine>> {
    let lines = parse_lrc(r["syncedLyrics"].as_str()?);
    lines.iter().any(|l| !l.text.is_empty()).then_some(lines)
}

/// The words without timing: the plain lyrics, or the synced ones with their time stamps dropped.
fn plain_of(r: &Value) -> Option<String> {
    let plain = r["plainLyrics"].as_str().map(str::trim).filter(|p| !p.is_empty());
    if let Some(p) = plain {
        return Some(p.to_string());
    }
    synced_of(r).map(|ls| ls.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n"))
}

/// Lengths can differ this much and still be the same recording (LRCLIB stores whole seconds,
/// players report 269.21).
pub const SAME_CUT_SECS: f64 = 4.0;

/// Lengths further apart than this are a different take altogether (a live or extended version):
/// its timing isn't used.
pub const OTHER_CUT_SECS: f64 = 90.0;

/// From the records that are this song: timed lyrics of the same cut (length within
/// `SAME_CUT_SECS`) first. Failing that, the timed lyrics of the nearest other cut: a music
/// video's extra seconds are often at its end, so the lines still land; when they don't, the
/// − / + nudge on the Media page moves them (untimed words were the worse choice: nothing to
/// nudge, nothing on the pill). The words untimed only when no record has timing.
fn choose(records: &[&Value], duration: f64) -> Option<(Lyrics, String)> {
    let off = |r: &Value| match r["duration"].as_f64() {
        Some(d) if duration > 1.0 && d > 0.0 => (d - duration).abs(),
        _ => 0.0,
    };
    let desc = |r: &Value| {
        format!(
            "#{} \"{}\" by {} ({:.0} s, playing {:.1} s)",
            r["id"],
            r["trackName"].as_str().unwrap_or(""),
            r["artistName"].as_str().unwrap_or(""),
            r["duration"].as_f64().unwrap_or(0.0),
            duration
        )
    };
    let best_synced = records
        .iter()
        .filter(|r| off(r) <= OTHER_CUT_SECS)
        .filter_map(|r| synced_of(r).map(|ls| (off(r), ls, *r)))
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    if let Some((o, lines, r)) = best_synced {
        let kind = if o <= SAME_CUT_SECS { "timed" } else { "timed for another cut" };
        return Some((Lyrics::Synced(lines), format!("{} {}", kind, desc(r))));
    }
    if let Some(r) = records.iter().find(|r| r["instrumental"].as_bool() == Some(true)) {
        return Some((Lyrics::Instrumental, format!("instrumental {}", desc(r))));
    }
    let mut by_off: Vec<&&Value> = records.iter().collect();
    by_off.sort_by(|a, b| off(a).partial_cmp(&off(b)).unwrap_or(std::cmp::Ordering::Equal));
    by_off
        .into_iter()
        .find_map(|r| plain_of(r).map(|p| (Lyrics::Plain(p), format!("untimed {}", desc(r)))))
}

/// Looks the song up. `Ok(None)` = LRCLIB has nothing for it.
pub fn fetch(title: &str, artist: &str, duration: f64) -> Result<Option<Lyrics>, String> {
    let mut last_err = None;
    let mut queries: Vec<(String, String, String)> = candidates(title, artist)
        .into_iter()
        .map(|(a, t)| {
            let mut url = format!("https://lrclib.net/api/search?track_name={}", urlencoding::encode(&t));
            if !a.is_empty() {
                url.push_str(&format!("&artist_name={}", urlencoding::encode(&a)));
            }
            (url, a, t)
        })
        .collect();
    // last resort: the words of the title and artist as free text
    if let Some((a, t)) = candidates(title, artist).into_iter().last() {
        let q = format!("{} {}", a, t);
        queries.push((format!("https://lrclib.net/api/search?q={}", urlencoding::encode(q.trim())), a, t));
    }
    let artist_clean = clean_artist(artist);
    for (url, a, t) in queries {
        match get_json(&url) {
            Ok(v) => {
                let results = v.as_array().cloned().unwrap_or_default();
                let wanted: Vec<&Value> = results
                    .iter()
                    .filter(|r| record_matches(r, &t, &[a.as_str(), artist_clean.as_str()]))
                    .collect();
                crate::app_info::log_trace(&format!(
                    "lyrics: \"{}\" by \"{}\": {} results, {} are this song",
                    t,
                    a,
                    results.len(),
                    wanted.len()
                ));
                if let Some((l, why)) = choose(&wanted, duration) {
                    crate::app_info::log_trace(&format!("lyrics: using {}", why));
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

/// The line the closed pill shows at `pos`: the one being sung, but nothing during a pause line
/// ("" in the LRC), and nothing once a line has stood for 10 s over a long gap (an instrumental
/// break or the outro without a pause marker), so the pill goes back to the song's title.
pub fn pill_line(lines: &[LyricLine], pos: f64) -> Option<usize> {
    let i = line_at(lines, pos)?;
    let line = &lines[i];
    if line.text.trim().is_empty() {
        return None;
    }
    let next = lines.get(i + 1).map_or(f64::INFINITY, |n| n.t);
    if pos - line.t > 10.0 && next - line.t > 12.0 {
        return None;
    }
    Some(i)
}

/// CJK, Hangul, kana, full-width forms: about one em wide.
fn is_wide(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x115F | 0x2E80..=0x303E | 0x3041..=0x33FF | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF | 0xA960..=0xA97F | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6)
}

/// Rough drawn width of `text` in the UI font (Inter, DemiBold) at `px` pixels, from per-character
/// classes. Leans a little wide: the pill centres the line in whatever room is left.
pub fn est_width(text: &str, px: f64) -> f64 {
    let em: f64 = text
        .chars()
        .map(|c| match c {
            ' ' => 0.27,
            'i' | 'l' | 'j' | 'I' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' | '\u{2019}' => 0.28,
            'f' | 't' | 'r' | '(' | ')' | '[' | ']' | '-' | '"' => 0.40,
            'm' | 'w' | 'M' | 'W' => 0.86,
            c if c.is_ascii_uppercase() => 0.68,
            c if c.is_ascii_digit() => 0.60,
            c if is_wide(c) => 1.0,
            _ => 0.57,
        })
        .sum();
    em * px * 1.04
}

/// How wide a song's lines usually are (the 75th percentile, so one very long line doesn't make
/// the pill huge for the whole song; the pill shrinks or glides the few longer ones).
pub fn typical_width(lines: &[LyricLine], px: f64) -> f64 {
    let mut w: Vec<f64> = lines
        .iter()
        .filter(|l| !l.text.trim().is_empty())
        .map(|l| est_width(&l.text, px))
        .collect();
    if w.is_empty() {
        return 0.0;
    }
    w.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    w[((w.len() - 1) as f64 * 0.75).round() as usize]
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
    fn pill_shows_sung_lines_and_steps_aside_in_gaps() {
        let l = parse_lrc("[00:05.00]a\n[00:08.00]\n[00:20.00]b\n[01:00.00]c");
        assert_eq!(pill_line(&l, 4.0), None); // intro
        assert_eq!(pill_line(&l, 6.0), Some(0));
        assert_eq!(pill_line(&l, 9.0), None); // pause line (index 1)
        assert_eq!(pill_line(&l, 25.0), Some(2));
        assert_eq!(pill_line(&l, 31.0), None); // held 11 s over a 40 s gap
        assert_eq!(pill_line(&l, 65.0), Some(3));
        assert_eq!(pill_line(&l, 75.0), None); // outro
    }

    #[test]
    fn width_estimates_are_sane() {
        let w = est_width("Hold on, hold on", 12.0);
        assert!(w > 80.0 && w < 110.0, "{}", w);
        // CJK is about one em per character
        let k = est_width("사랑해요", 12.0);
        assert!(k > 46.0 && k < 54.0, "{}", k);
        let l = parse_lrc("[00:01.00]short\n[00:02.00]\n[00:03.00]a much longer line than the others in this song\n[00:04.00]mid length one\n[00:05.00]tiny");
        let t = typical_width(&l, 12.0);
        assert!((t - est_width("mid length one", 12.0)).abs() < 0.01, "{}", t);
        assert_eq!(typical_width(&[], 12.0), 0.0);
    }

    #[test]
    fn titles_lose_video_noise_and_credits() {
        assert_eq!(clean_title("Bohemian Rhapsody (Official Video)"), "Bohemian Rhapsody");
        assert_eq!(clean_title("Song [Official Music Video] [4K]"), "Song");
        assert_eq!(clean_title("Yesterday - Remastered 2009"), "Yesterday");
        assert_eq!(clean_title("Song (feat. Someone) (Lyric Video)"), "Song");
        assert_eq!(clean_title("Song (Acoustic)"), "Song (Acoustic)");
        assert_eq!(clean_title("Song | Official Music Video"), "Song");
        assert_eq!(clean_title("Lagu (Video Klip Resmi)"), "Lagu");
        assert_eq!(clean_title("Plain"), "Plain");
        // a tail that is the song (with noise in it) stays
        assert_eq!(
            clean_title("for Revenge - Samudra Cahaya feat. Bounty Ramdhan (From \u{201c}5 cm: Revolusi Hati\u{201d} Movie) | Visualizer"),
            "for Revenge - Samudra Cahaya feat. Bounty Ramdhan"
        );
    }

    #[test]
    fn core_title_drops_the_artist_and_credits() {
        let yt = "for Revenge - Samudra Cahaya feat. Bounty Ramdhan (From \u{201c}5 cm: Revolusi Hati\u{201d} Movie) | Visualizer";
        assert_eq!(core_title(yt, "for Revenge"), "Samudra Cahaya");
        assert_eq!(core_title("for Revenge - Sadrah (Official Lyric Video)", "for Revenge"), "Sadrah");
        assert_eq!(core_title("betty (feat. White Chorus)", "Hindia"), "betty");
        assert_eq!(core_title("Song - Band", "Band"), "Song");
        assert_eq!(core_title("Queen - Bohemian Rhapsody", "Uploader"), "Queen - Bohemian Rhapsody");
    }

    #[test]
    fn candidates_use_the_song_not_the_band() {
        let yt = "for Revenge - Samudra Cahaya feat. Bounty Ramdhan (From \u{201c}5 cm: Revolusi Hati\u{201d} Movie) | Visualizer";
        assert_eq!(candidates(yt, "for Revenge"), vec![("for Revenge".into(), "Samudra Cahaya".into())]);
        assert_eq!(
            candidates("Queen - Bohemian Rhapsody (Official Video)", "Queen Official"),
            vec![("Queen".into(), "Bohemian Rhapsody".into())]
        );
        assert_eq!(
            candidates("Blinding Lights", "The Weeknd - Topic"),
            vec![("The Weeknd".into(), "Blinding Lights".into())]
        );
        // an uploader's channel: try the artist from the title first
        let c = candidates("Queen - Bohemian Rhapsody", "Some Uploader");
        assert_eq!(c[0], ("Queen".into(), "Bohemian Rhapsody".into()));
        assert_eq!(c.len(), 3);
    }

    fn rec(id: i64, track: &str, artist: &str, dur: f64, synced: Option<&str>, plain: Option<&str>) -> Value {
        serde_json::json!({ "id": id, "trackName": track, "artistName": artist, "duration": dur,
            "syncedLyrics": synced, "plainLyrics": plain, "instrumental": false })
    }

    #[test]
    fn only_records_of_this_song_count() {
        // LRCLIB's search for the band returns its other songs: none of them may be used
        let sadrah = rec(1, "for Revenge - Sadrah (Official Lyric Video)", "for Revenge", 248.0, Some("[00:19.91]Aku"), None);
        let jakarta = rec(2, "For Revenge X Stereo Wall - Jakarta Hari Ini", "for Revenge", 225.0, Some("[00:00.97]Jakarta"), None);
        let samudra = rec(3, "Samudra Cahaya (feat. Bounty Ramdhan)", "for Revenge", 246.0, Some("[00:20.00]x"), None);
        assert!(!record_matches(&sadrah, "Samudra Cahaya", &["for Revenge"]));
        assert!(!record_matches(&jakarta, "Samudra Cahaya", &["for Revenge"]));
        assert!(record_matches(&samudra, "Samudra Cahaya", &["for Revenge"]));
        // same song, artist credited differently
        let betty = rec(4, "betty (feat. White Chorus)", "Hindia & White Chorus", 269.0, Some("[00:03.59]x"), None);
        assert!(record_matches(&betty, "betty", &["Hindia"]));
        // same name, someone else's song
        let other = rec(5, "betty", "Taylor Swift", 294.0, Some("[00:01.00]x"), None);
        assert!(!record_matches(&other, "betty", &["Hindia"]));
    }

    #[test]
    fn timing_prefers_the_same_cut_but_keeps_timing() {
        let a = rec(1, "s", "a", 200.0, None, Some("words"));
        let b = rec(2, "s", "a", 260.0, Some("[00:01.00]x"), Some("words"));
        let c = rec(3, "s", "a", 203.0, Some("[00:01.00]y"), Some("words"));
        let picked = choose(&[&a, &b, &c], 200.4).unwrap().0;
        assert_eq!(picked, Lyrics::Synced(parse_lrc("[00:01.00]y")));
        // only another cut is timed (YouTube Music's 249.8 s video vs the 221 s album timing):
        // its timing, not untimed words
        let picked = choose(&[&a, &b], 200.4).unwrap().0;
        assert_eq!(picked, Lyrics::Synced(parse_lrc("[00:01.00]x")));
        // a different take altogether (90 s+ apart): the words untimed
        let far = rec(4, "s", "a", 400.0, Some("[00:01.00]z"), None);
        let picked = choose(&[&a, &far], 200.4).unwrap().0;
        assert_eq!(picked, Lyrics::Plain("words".into()));
        // the player doesn't say how long: any timed one
        assert!(matches!(choose(&[&a, &b], 0.0).unwrap().0, Lyrics::Synced(_)));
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
