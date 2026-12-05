//! Durations typed in the launcher, for its timer: `5 min`, `5m`, `1h30`, `1 h 30 min`, `90s`,
//! `1.5 hours`, `timer 25`, and the Indonesian `5 menit`, `1 jam`, `30 detik`.

/// The longest timer the launcher starts (the Timer page's own limit).
pub const MAX_TIMER_SECS: u64 = 600 * 60;

#[derive(Debug, PartialEq)]
enum Tok {
    Num(f64),
    Word(String),
}

fn tokens(q: &str) -> Option<Vec<Tok>> {
    let chars: Vec<char> = q.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    // "1.5" and the Indonesian "1,5": a separator between digits is a decimal point
                    || (matches!(chars[i], '.' | ',')
                        && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())))
            {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            out.push(Tok::Num(text.replace(',', ".").parse().ok()?));
        } else if c.is_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            out.push(Tok::Word(chars[start..i].iter().collect::<String>().to_lowercase()));
        } else if c.is_whitespace() || c == ',' || c == '&' {
            i += 1;
        } else {
            return None; // anything else (":", "/", "+" …) is not a duration
        }
    }
    Some(out)
}

/// Seconds per unit word.
fn unit_secs(w: &str) -> Option<f64> {
    match w {
        "s" | "sec" | "secs" | "second" | "seconds" | "detik" | "dtk" => Some(1.0),
        "m" | "min" | "mins" | "minute" | "minutes" | "menit" | "mnt" => Some(60.0),
        "h" | "hr" | "hrs" | "hour" | "hours" | "jam" => Some(3600.0),
        _ => None,
    }
}

/// A timer length typed in the launcher, in whole seconds (1 s … 10 h). The whole query must be a
/// duration, so "5 minute crafts" stays an app search. A bare number counts only after "timer"
/// (`timer 25` = 25 min); a number after hours or minutes without a unit is the next smaller unit
/// (`1h30` = 1 h 30 min, `2m30` = 2 min 30 s).
pub fn parse_timer(query: &str) -> Option<u64> {
    let mut toks = tokens(query.trim())?;
    let is_name = |t: &Tok| matches!(t, Tok::Word(w) if w == "timer" || w == "countdown");
    // "5 min timer"
    let mut named = false;
    if toks.len() > 1 && toks.last().is_some_and(is_name) {
        toks.pop();
        named = true;
    }
    let mut it = toks.into_iter().peekable();

    // "timer 5 min", "set a timer for 5 min", "countdown 90s"
    while let Some(Tok::Word(w)) = it.peek() {
        match w.as_str() {
            "timer" | "countdown" => named = true,
            "set" | "a" | "for" | "start" => {}
            _ => break,
        }
        it.next();
    }

    let mut total = 0.0;
    let mut parts = 0;
    // seconds per unit of the part before (a number without a unit is one unit smaller)
    let mut last_unit: Option<f64> = None;
    while let Some(tok) = it.next() {
        let n = match tok {
            Tok::Num(n) => n,
            Tok::Word(w) if matches!(w.as_str(), "and" | "dan") && parts > 0 => continue,
            Tok::Word(_) => return None,
        };
        let unit = match it.peek() {
            Some(Tok::Word(w)) => match unit_secs(w) {
                Some(u) => {
                    it.next();
                    u
                }
                None => return None,
            },
            _ => match last_unit {
                Some(u) if u > 1.0 => u / 60.0,
                Some(_) => return None,
                // a bare number: minutes, but only when "timer" said what it is
                None if named => 60.0,
                None => return None,
            },
        };
        total += n * unit;
        parts += 1;
        last_unit = Some(unit);
    }
    if parts == 0 {
        return None;
    }
    let secs = total.round();
    (secs >= 1.0 && secs <= MAX_TIMER_SECS as f64).then_some(secs as u64)
}

/// "5 min", "1 h 30 min", "90 s" → for the launcher's "Start a … timer".
pub fn fmt_duration(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    let mut parts = Vec::new();
    if h > 0 {
        parts.push(format!("{} h", h));
    }
    if m > 0 {
        parts.push(format!("{} min", m));
    }
    if s > 0 {
        parts.push(format!("{} s", s));
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_people_type() {
        for (q, secs) in [
            ("5 min", 300),
            ("5min", 300),
            ("5m", 300),
            ("5 minutes", 300),
            ("1 minute", 60),
            ("90s", 90),
            ("30 sec", 30),
            ("1h", 3600),
            ("1.5h", 5400),
            ("1h30", 5400),
            ("1h30m", 5400),
            ("1 h 30 min", 5400),
            ("1 hour and 15 minutes", 4500),
            ("2m30", 150),
            ("2m 30s", 150),
            ("timer 25", 1500),
            ("timer 5 min", 300),
            ("set a timer for 10 min", 600),
            ("5 min timer", 300),
            ("25 timer", 1500),
            ("countdown 45s", 45),
            ("  10 MIN  ", 600),
            ("5 menit", 300),
            ("1 jam 30 menit", 5400),
            ("30 detik", 30),
            ("1,5 jam", 5400),
        ] {
            assert_eq!(parse_timer(q), Some(secs), "{q}");
        }
    }

    #[test]
    fn not_durations() {
        for q in [
            "5",              // a bare number is a calculation, not a timer
            "timer",          // no length
            "timer timer",
            "5 minute crafts", // an app
            "spotify",
            "0 min",
            "11 h",           // longer than the Timer page allows
            "1:30",
            "5 + 5 min",
            "m5",
            "30s5",           // no unit below seconds
            "and 5 min",
        ] {
            assert_eq!(parse_timer(q), None, "{q}");
        }
    }

    #[test]
    fn the_launcher_offers_the_timer_first() {
        let apps = crate::launcher::AppIndex::new();
        let s = crate::store::AppSettings::default();
        let top = &apps.search("1h30", &s)[0];
        assert_eq!((top.kind, top.title.as_str()), ("action", "Start a 1 h 30 min timer"));
        assert!(matches!(top.action, crate::launcher::LaunchAction::StartTimerSecs(5400)));
        // a bare number stays a number
        assert!(apps.search("25", &s).iter().all(|r| !r.key.starts_with("timer:")));
    }

    #[test]
    fn durations_read_back() {
        assert_eq!(fmt_duration(300), "5 min");
        assert_eq!(fmt_duration(5400), "1 h 30 min");
        assert_eq!(fmt_duration(150), "2 min 30 s");
        assert_eq!(fmt_duration(3600), "1 h");
        assert_eq!(fmt_duration(45), "45 s");
    }
}
