//! Durations typed in the launcher, for its timer: `5 min`, `5m`, `1h30`, `1 h 30 min`, `90s`,
//! `1.5 hours`, `timer 25`, `1:50`, `1.50 min`, and the Indonesian `5 menit`, `1 jam`, `30 detik`.
//!
//! How a number with a separator reads:
//! - a colon is a clock: `1:50` = 1 min 50 s, `1:30 h` = 1 h 30 min, `1:30:00` = 1 h 30 min;
//! - a dot with exactly two digits after it (below 60) is a clock too, the way times are written
//!   (`10.30`): `1.50 min` = 1 min 50 s, `1.30 jam` = 1 h 30 min;
//! - otherwise it's a decimal: `1.5 min` = 1 min 30 s, and the comma, Indonesian's decimal mark,
//!   always (`1,5 jam` = 1 h 30 min).
//!
//! The launcher's result spells the length out ("Start a 1 min 50 s timer"), so how it was read is
//! on screen before Enter.

/// The longest timer the launcher starts (the Timer page's own limit).
pub const MAX_TIMER_SECS: u64 = 600 * 60;

#[derive(Debug, PartialEq)]
enum Tok {
    /// A number. `clock`: it was written `w.ff`, two digits after a dot (`1.50`): the whole part
    /// and those digits, read as the next smaller unit when they're below 60.
    Num { value: f64, clock: Option<(f64, f64)> },
    /// `1:50` or `1:30:00`
    Clock(Vec<u64>),
    Word(String),
}

fn digits(chars: &[char], i: &mut usize) -> String {
    let start = *i;
    while *i < chars.len() && chars[*i].is_ascii_digit() {
        *i += 1;
    }
    chars[start..*i].iter().collect()
}

fn tokens(q: &str) -> Option<Vec<Tok>> {
    let chars: Vec<char> = q.chars().collect();
    let digit_at = |i: usize| chars.get(i).is_some_and(|d| d.is_ascii_digit());
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() || (c == '.' && digit_at(i + 1)) {
            let whole = digits(&chars, &mut i);
            if i < chars.len() && chars[i] == ':' && digit_at(i + 1) {
                // a clock: 1:50, 1:30:00
                let mut parts = vec![whole.parse().ok()?];
                while i < chars.len() && chars[i] == ':' && digit_at(i + 1) {
                    i += 1;
                    parts.push(digits(&chars, &mut i).parse().ok()?);
                }
                out.push(Tok::Clock(parts));
            } else if i < chars.len() && matches!(chars[i], '.' | ',') && digit_at(i + 1) {
                let sep = chars[i];
                i += 1;
                let frac = digits(&chars, &mut i);
                let value: f64 = format!("{}.{}", if whole.is_empty() { "0" } else { &whole }, frac).parse().ok()?;
                let clock = (sep == '.' && frac.len() == 2)
                    .then(|| (whole.parse().unwrap_or(0.0), frac.parse().unwrap_or(0.0)));
                out.push(Tok::Num { value, clock });
            } else {
                out.push(Tok::Num { value: whole.parse().ok()?, clock: None });
            }
        } else if c.is_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            out.push(Tok::Word(chars[start..i].iter().collect::<String>().to_lowercase()));
        } else if c.is_whitespace() || c == ',' || c == '&' {
            i += 1;
        } else {
            return None; // anything else ("/", "+", a stray ":" …) is not a duration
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
        // the unit word after this part, if there is one (taken off the list)
        let mut next_unit = || match it.peek() {
            Some(Tok::Word(w)) => {
                let u = unit_secs(w);
                if u.is_some() {
                    it.next();
                }
                u.ok_or(())
            }
            _ => Ok(0.0),
        };
        let (value, clock) = match tok {
            Tok::Num { value, clock } => (value, clock),
            Tok::Clock(p) => {
                let secs = match (p.as_slice(), next_unit()) {
                    // h:mm:ss: nothing may follow
                    ([h, m, s], Ok(u)) if u == 0.0 && *m < 60 && *s < 60 => (h * 3600 + m * 60 + s) as f64,
                    // a:b in the unit after it (minutes when there's none): 1:50, 1:30 h
                    ([a, b], Ok(u)) if *b < 60 => {
                        let u = if u == 0.0 { 60.0 } else { u };
                        if u <= 1.0 {
                            return None; // no unit below seconds
                        }
                        *a as f64 * u + *b as f64 * u / 60.0
                    }
                    _ => return None,
                };
                total += secs;
                parts += 1;
                last_unit = Some(1.0); // nothing smaller can follow a clock
                continue;
            }
            Tok::Word(w) if matches!(w.as_str(), "and" | "dan") && parts > 0 => continue,
            Tok::Word(_) => return None,
        };
        let unit = match next_unit() {
            Err(()) => return None,
            Ok(u) if u > 0.0 => u,
            Ok(_) => match last_unit {
                Some(u) if u > 1.0 => u / 60.0,
                Some(_) => return None,
                // a bare number: minutes, but only when "timer" said what it is
                None if named => 60.0,
                None => return None,
            },
        };
        total += match clock {
            // 1.50 min: one minute and fifty seconds (a dot read as a clock)
            Some((whole, part)) if part < 60.0 && unit > 1.0 => whole * unit + part * unit / 60.0,
            _ => value * unit,
        };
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
            // a dot and two digits is a clock, like a time written 10.30
            ("1.50 min", 110),
            ("1.50min", 110),
            ("2.05 menit", 125),
            ("1.30 h", 5400),
            ("1.30 jam", 5400),
            ("timer 1.50", 110),
            ("0.45 min", 45),
            // … unless the digits can't be a clock, or it's one digit, or a comma (a decimal)
            ("0.75 h", 2700),
            ("1.5 min", 90),
            ("1,50 menit", 90),
            ("2.5 m", 150),
            // a colon is a clock: m:ss, or a:b in the unit after it, or h:mm:ss
            ("1:50", 110),
            ("timer 1:50", 110),
            ("0:45", 45),
            ("10:00 min", 600),
            ("1:30 h", 5400),
            ("1:30 jam", 5400),
            ("1:30:00", 5400),
            ("0:01:30", 90),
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
            "1.50",           // a bare number, even written like a time
            "1:75",           // not a clock
            "1:30:00 h",
            "1:30 s",         // nothing below seconds
            "1:2:3:4",
            "1:",
            "1:30 crafts",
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
