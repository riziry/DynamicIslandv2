//! Animation moments: each thing the island animates, switched and tuned on its own, the way
//! Hyprland's `animations` section works.
//!
//! In the config file:
//!
//! ```text
//! animations {
//!     # name = on|off [, pace [, curve [, style]]]
//!     bump  = off
//!     pages = on, 0.8, snappy, fade
//! }
//! curves {
//!     snappy = 0.05, 0.9, 0.1, 1.05      # a cubic Bézier: x1, y1, x2, y2
//! }
//! ```
//!
//! The moments form a tree with `global` at the root (`MOMENTS`, parents first). A field left out
//! (or empty) comes from the parent, so `island = on, 1.4` slows the island and every moment under
//! it that sets no pace of its own. A curve passes down only to moments a curve can change (springs
//! and hand-made choreographies keep their own motion); styles belong to one moment and don't pass
//! down. `global = off` is the master switch, the same as `animation:speed = off`.
//!
//! The Settings window's switches write the same lines (`set_on`, action `settings:setMoment`).
//! QML gets the resolved table in the theme slice (`motion.moments`, from `slice`) and reads it
//! through the `Motion` singleton: `Motion.enabled("bump")`, `Motion.dur("shine", 760)`,
//! `Motion.curve("shine", Easing.InOutCubic)`, `Motion.style("pages")`, `Motion.strength("bump")`.

use crate::store::AppSettings;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// What a moment's fourth field (its style) can be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Styles {
    None,
    /// One of these words (the first is the usual one, unless a setting picks another).
    Words(&'static [&'static str]),
    /// A strength, `NN%` (100% = as designed, 0 .. 300%).
    Percent,
}

pub struct Moment {
    pub name: &'static str,
    pub parent: Option<&'static str>,
    /// A curve changes it (else it moves on a spring or a hand-timed choreography).
    pub curve: bool,
    pub styles: Styles,
    pub doc: &'static str,
}

macro_rules! m {
    ($name:literal, $parent:expr, $curve:expr, $styles:expr, $doc:literal) => {
        Moment { name: $name, parent: $parent, curve: $curve, styles: $styles, doc: $doc }
    };
}

use Styles::{Percent, Words};

/// Every moment, parents before their children.
pub const MOMENTS: &[Moment] = &[
    m!("global", None, true, Styles::None, "Everything. Off = no animation at all (like speed = off); its pace and curve pass down to the rest"),
    m!("island", Some("global"), true, Words(&["bouncy", "smooth"]), "The island changing shape: opening, closing, resizing for a note. Its usual curve is a spring; any other curve glides instead"),
    m!("hover", Some("island"), false, Styles::None, "The pill growing a little under the pointer and dipping as you press it"),
    m!("bump", Some("island"), false, Percent, "The nudge when a notification or event arrives (or the floating to-do lands back in the island)"),
    m!("shine", Some("island"), true, Styles::None, "Light running along the border as the island opens"),
    m!("morph", Some("island"), true, Styles::None, "Switching between pill and notch, and dropping to the tab over fullscreen apps"),
    m!("ping", Some("island"), true, Percent, "Over fullscreen apps, the tab stretching in a note's color instead of opening (off: it only lights up)"),
    m!("shake", Some("island"), true, Percent, "The shake when a countdown ends"),
    m!("bubbles", Some("island"), false, Styles::None, "The clock and timer bubbles splitting off the pill and merging back"),
    m!("pages", Some("global"), true, Words(&["slide", "fade"]), "Going from page to page. Its usual curve is a spring; any other curve glides instead"),
    m!("content", Some("global"), true, Styles::None, "What's inside the island (animation:content_motion is its switch)"),
    m!("cascade", Some("content"), true, Styles::None, "A page's parts arriving one after another as it opens"),
    m!("text", Some("content"), true, Styles::None, "Digits and words rolling as they change, and the line being sung on the pill"),
    m!("pill", Some("content"), true, Styles::None, "The closed island's content gliding in from its ends when what it shows changes"),
    m!("fly", Some("content"), false, Styles::None, "Home's clock shrinking into the closed pill's clock as the island closes"),
    m!("notifications", Some("content"), true, Words(&["slide", "fade"]), "A note's or event's content coming in, and its counter popping when another message stacks on it"),
    m!("effects", Some("global"), true, Styles::None, "Little extras"),
    m!("confetti", Some("effects"), false, Percent, "Party confetti (a stronger style throws more)"),
    m!("charging", Some("effects"), true, Styles::None, "The battery filling up on the charging note, and the shine running through it"),
    m!("drop", Some("effects"), false, Styles::None, "The marching outline and bobbing arrow while a file is dragged over the island"),
];

/// Curves every moment can use by name; `default` is the moment's own. QML's `Motion.curve` maps
/// the same names to Qt's easing types: keep the two lists in step.
pub const BUILTIN_CURVES: &[(&str, &str)] = &[
    ("default", "the moment's own curve (or spring)"),
    ("linear", "the same speed all the way"),
    ("ease_in", "starts slowly"),
    ("ease_out", "ends slowly"),
    ("ease_in_out", "slow at both ends"),
    ("soft", "a long, soft landing"),
    ("sine", "gentle at both ends"),
    ("expo", "a quick start and a long tail"),
    ("overshoot", "goes a little past, then settles back"),
    ("bounce", "bounces as it lands"),
    ("elastic", "wobbles as it lands"),
];

pub fn find(name: &str) -> Option<&'static Moment> {
    MOMENTS.iter().find(|m| m.name.eq_ignore_ascii_case(name))
}

/// A curve name the user may define in `curves` (not a built-in one).
pub fn valid_curve_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 32
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!("`{}` can't be a curve's name (letters, digits, - and _)", name));
    }
    if BUILTIN_CURVES.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
        return Err(format!("`{}` is a built-in curve: pick another name", name));
    }
    Ok(())
}

/// `x1, y1, x2, y2` of a cubic Bézier from (0,0) to (1,1), like CSS's cubic-bezier() and
/// Hyprland's `bezier`. The x values stay within 0..1; the y values may overshoot.
pub fn parse_bezier(raw: &str) -> Result<[f64; 4], String> {
    let nums: Vec<f64> = raw
        .split(',')
        .map(|p| p.trim().parse::<f64>().ok().filter(|f| f.is_finite()))
        .collect::<Option<Vec<f64>>>()
        .ok_or_else(|| format!("`{}` isn't four numbers (x1, y1, x2, y2)", raw.trim()))?;
    if nums.len() != 4 {
        return Err(format!("a curve is four numbers (x1, y1, x2, y2), found {}", nums.len()));
    }
    if !(0.0..=1.0).contains(&nums[0]) || !(0.0..=1.0).contains(&nums[2]) {
        return Err("a curve's x1 and x2 are between 0 and 1".into());
    }
    if nums[1].abs() > 4.0 || nums[3].abs() > 4.0 {
        return Err("a curve's y1 and y2 are between -4 and 4".into());
    }
    Ok([nums[0], nums[1], nums[2], nums[3]])
}

/// One moment's line, as written: every field may be left out (inherited).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spec {
    pub on: Option<bool>,
    pub pace: Option<f64>,
    /// a built-in curve or one from `curves`, lower case; "default" = the moment's own
    pub curve: Option<String>,
    pub style: Option<String>,
}

pub const PACE_MIN: f64 = 0.1;
pub const PACE_MAX: f64 = 5.0;

impl Spec {
    /// Reads `on|off [, pace [, curve [, style]]]` for `m`. `curve_known` says whether a curve name
    /// exists (built-in names always do).
    pub fn parse(m: &Moment, raw: &str, curve_known: &dyn Fn(&str) -> bool) -> Result<Spec, String> {
        let fields: Vec<&str> = raw.split(',').map(str::trim).collect();
        if fields.len() > 4 {
            return Err(format!(
                "`{}` has more than four values (on|off, pace, curve, style)",
                raw.trim()
            ));
        }
        let get = |i: usize| fields.get(i).copied().filter(|f| !f.is_empty());
        let mut spec = Spec::default();
        if let Some(f) = get(0) {
            spec.on = Some(match f.to_ascii_lowercase().as_str() {
                "on" | "true" | "yes" | "1" => true,
                "off" | "false" | "no" | "0" => false,
                _ => return Err(format!("`{}` isn't on or off", f)),
            });
        }
        if let Some(f) = get(1) {
            let n = f
                .trim_end_matches(['x', 'X'])
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite() && (PACE_MIN..=PACE_MAX).contains(n))
                .ok_or_else(|| {
                    format!("pace `{}` isn't a number from 0.1 to 5 (1 = as designed, 2 = twice as long)", f)
                })?;
            spec.pace = Some(n);
        }
        if let Some(f) = get(2) {
            let c = f.to_ascii_lowercase();
            if c != "default" && !m.curve {
                return Err(format!(
                    "`{}` keeps its own motion: a curve doesn't change it (leave the curve empty)",
                    m.name
                ));
            }
            if !BUILTIN_CURVES.iter().any(|(n, _)| *n == c) && !curve_known(&c) {
                let all: Vec<&str> = BUILTIN_CURVES.iter().map(|(n, _)| *n).collect();
                return Err(format!(
                    "unknown curve `{}` (one of: {}, or one you define in `curves`)",
                    f,
                    all.join(", ")
                ));
            }
            spec.curve = Some(c);
        }
        if let Some(f) = get(3) {
            let low = f.to_ascii_lowercase();
            spec.style = Some(match m.styles {
                Styles::None => return Err(format!("`{}` has no styles", m.name)),
                Styles::Words(words) => {
                    if !words.contains(&low.as_str()) {
                        return Err(format!("`{}` isn't a style of `{}` ({})", f, m.name, words.join(" | ")));
                    }
                    low
                }
                Styles::Percent => {
                    let n = low
                        .trim_end_matches('%')
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite() && (0.0..=300.0).contains(n))
                        .ok_or_else(|| format!("`{}` isn't a strength from 0% to 300%", f))?;
                    let r = (n * 10.0).round() / 10.0;
                    if r.fract() == 0.0 { format!("{}%", r as i64) } else { format!("{}%", r) }
                }
            });
        }
        Ok(spec)
    }

    /// The line as the config file writes it: empty trailing fields left out.
    pub fn to_line(&self) -> String {
        let mut f = vec![
            self.on.map(|b| if b { "on" } else { "off" }.to_string()).unwrap_or_default(),
            self.pace.map(fmt_num).unwrap_or_default(),
            self.curve.clone().unwrap_or_default(),
            self.style.clone().unwrap_or_default(),
        ];
        while f.last().is_some_and(|s| s.is_empty()) {
            f.pop();
        }
        f.join(", ")
    }
}

fn fmt_num(n: f64) -> String {
    let r = (n * 1000.0).round() / 1000.0;
    if r.fract() == 0.0 {
        format!("{:.1}", r)
    } else {
        r.to_string()
    }
}

/// Reads a stored line leniently (settings.json, or a curve the file no longer defines): what
/// can't be read is left to the parent.
fn spec_of(s: &AppSettings, m: &Moment) -> Spec {
    let Some(raw) = s.animations.get(m.name) else {
        return Spec::default();
    };
    Spec::parse(m, raw, &|_| true).unwrap_or_default()
}

/// Settings.json may hold lines written by hand or by an older version: keep the readable ones,
/// in their written form (curve names aren't checked here: the file's `curves` come later).
pub fn normalize(map: &mut BTreeMap<String, String>) {
    let old = std::mem::take(map);
    for (name, raw) in old {
        if let Some(m) = find(&name) {
            if let Ok(spec) = Spec::parse(m, &raw, &|_| true) {
                map.insert(m.name.to_string(), spec.to_line());
            }
        }
    }
}

/// Switches one moment on or off, keeping the rest of its line (the Settings window's switches).
pub fn set_on(map: &mut BTreeMap<String, String>, name: &str, on: bool) -> bool {
    let Some(m) = find(name) else {
        return false;
    };
    let mut spec = map
        .get(m.name)
        .and_then(|raw| Spec::parse(m, raw, &|_| true).ok())
        .unwrap_or_default();
    spec.on = Some(on);
    map.insert(m.name.to_string(), spec.to_line());
    true
}

/// Sets a moment's whole line (`--ipc set animations:<name> <line>`); an empty line removes it.
pub fn set_line(
    map: &mut BTreeMap<String, String>,
    curves: &BTreeMap<String, [f64; 4]>,
    name: &str,
    raw: &str,
) -> Result<(), String> {
    let m = find(name).ok_or_else(|| unknown_moment(name))?;
    if raw.trim().is_empty() {
        map.remove(m.name);
        return Ok(());
    }
    let spec = Spec::parse(m, raw, &|c| curves.contains_key(c))?;
    map.insert(m.name.to_string(), spec.to_line());
    Ok(())
}

pub fn unknown_moment(name: &str) -> String {
    let all: Vec<&str> = MOMENTS.iter().map(|m| m.name).collect();
    format!("unknown animation `{}` (one of: {})", name, all.join(", "))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Curve {
    Named(String),
    Bezier([f64; 4]),
}

/// A moment as it plays: every field filled in from its line, its parents and the settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub on: bool,
    /// times its designed length (before the speed setting)
    pub pace: f64,
    /// None = the moment's own curve
    pub curve: Option<Curve>,
    pub style: String,
}

/// The usual style of `m`, which some settings pick.
fn builtin_style(m: &Moment, s: &AppSettings) -> String {
    match (m.name, m.styles) {
        ("island", _) => if s.springy { "bouncy" } else { "smooth" }.to_string(),
        ("pages", _) => if s.page_transition == 1 { "fade" } else { "slide" }.to_string(),
        (_, Words(w)) => w[0].to_string(),
        (_, Percent) => "100%".to_string(),
        _ => String::new(),
    }
}

/// Every moment resolved, in `MOMENTS` order.
pub fn resolve(s: &AppSettings) -> Vec<(&'static str, Resolved)> {
    let mut out: Vec<(&'static str, Resolved)> = Vec::with_capacity(MOMENTS.len());
    for m in MOMENTS {
        let parent = m
            .parent
            .and_then(|p| out.iter().find(|(n, _)| *n == p))
            .map(|(_, r)| r.clone())
            .unwrap_or(Resolved { on: true, pace: 1.0, curve: None, style: String::new() });
        let spec = spec_of(s, m);
        // content_motion is the content moment's switch when the file doesn't set it
        let usual_on = if m.name == "content" { parent.on && s.content_motion } else { parent.on };
        let curve = match spec.curve.as_deref() {
            Some("default") => None,
            Some(name) if BUILTIN_CURVES.iter().any(|(n, _)| *n == name) => Some(Curve::Named(name.to_string())),
            Some(name) => s.curves.get(name).map(|b| Curve::Bezier(*b)),
            None if m.curve => parent.curve.clone(),
            None => None,
        };
        out.push((
            m.name,
            Resolved {
                on: spec.on.unwrap_or(usual_on),
                pace: spec.pace.unwrap_or(parent.pace),
                curve,
                style: spec.style.unwrap_or_else(|| builtin_style(m, s)),
            },
        ));
    }
    out
}

/// What the theme slice carries: the speed scale QML multiplies every length by (the speed setting
/// times `global`'s pace; 0 = no animation), and `moments` for `Motion`. A moment's `k` is its pace
/// relative to `global`'s (already in the scale); `strength` is a percent style as a factor.
pub fn slice(s: &AppSettings) -> (f64, Value) {
    let all = resolve(s);
    let global = &all[0].1;
    let scale = if global.on { s.anim_scale() * global.pace } else { 0.0 };
    let mut moments = Map::new();
    for (name, r) in &all {
        let curve = match &r.curve {
            None => Value::Null,
            Some(Curve::Named(n)) => json!(n),
            Some(Curve::Bezier(b)) => json!(b),
        };
        let strength = r
            .style
            .strip_suffix('%')
            .and_then(|n| n.parse::<f64>().ok())
            .map(|p| p / 100.0)
            .unwrap_or(1.0);
        moments.insert(
            name.to_string(),
            json!({
                "on": r.on,
                "k": r.pace / global.pace.max(PACE_MIN),
                "curve": curve,
                "style": r.style,
                "strength": strength,
            }),
        );
    }
    (scale, Value::Object(moments))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(lines: &[(&str, &str)]) -> AppSettings {
        let mut s = AppSettings::default();
        for (k, v) in lines {
            s.animations.insert(k.to_string(), v.to_string());
        }
        s
    }

    fn get(s: &AppSettings, name: &str) -> Resolved {
        resolve(s).into_iter().find(|(n, _)| *n == name).unwrap().1
    }

    #[test]
    fn parents_come_first() {
        for (i, m) in MOMENTS.iter().enumerate() {
            if let Some(p) = m.parent {
                let pi = MOMENTS.iter().position(|x| x.name == p).expect(p);
                assert!(pi < i, "{} before its parent {}", m.name, p);
            } else {
                assert_eq!(i, 0, "only global is a root");
            }
        }
    }

    #[test]
    fn parses_hyprland_style_lines() {
        let bump = find("bump").unwrap();
        let none = |_: &str| false;
        assert_eq!(Spec::parse(bump, "off", &none).unwrap().to_line(), "off");
        assert_eq!(Spec::parse(bump, " on , 0.5 ", &none).unwrap().to_line(), "on, 0.5");
        assert_eq!(Spec::parse(bump, "yes, 2x, , 150", &none).unwrap().to_line(), "on, 2.0, , 150%");
        assert!(Spec::parse(bump, "on, 1, bounce", &none).is_err(), "bump is a spring");
        assert_eq!(Spec::parse(bump, "on, 1, default", &none).unwrap().curve.as_deref(), Some("default"));
        assert!(Spec::parse(bump, "maybe", &none).is_err());
        assert!(Spec::parse(bump, "on, 9", &none).is_err());
        assert!(Spec::parse(bump, "on, 1, , 400%", &none).is_err());
        assert!(Spec::parse(bump, "on, 1, , 1, extra", &none).is_err());

        let pages = find("pages").unwrap();
        assert_eq!(Spec::parse(pages, "on, , snappy, Fade", &|c| c == "snappy").unwrap().to_line(), "on, , snappy, fade");
        assert!(Spec::parse(pages, "on, , nope", &none).is_err());
        assert!(Spec::parse(pages, "on, , , sideways", &none).is_err());
        assert!(Spec::parse(find("shine").unwrap(), "on, 1, , big", &none).is_err());
    }

    #[test]
    fn children_inherit_what_they_leave_out() {
        let mut s = with(&[("island", "on, 1.5, bounce"), ("shine", "on, , default"), ("global", "on, 2")]);
        s.curves.insert("snappy".into(), [0.05, 0.9, 0.1, 1.05]);
        assert_eq!(get(&s, "morph").pace, 1.5);
        assert_eq!(get(&s, "morph").curve, Some(Curve::Named("bounce".into())));
        // "default" stops the parent's curve
        assert_eq!(get(&s, "shine").curve, None);
        // springs never take a curve, even one passed down
        assert_eq!(get(&s, "bump").curve, None);
        assert_eq!(get(&s, "pages").pace, 2.0);
        s.animations.insert("pages".into(), "on, , snappy".into());
        assert_eq!(get(&s, "pages").curve, Some(Curve::Bezier([0.05, 0.9, 0.1, 1.05])));
        // a curve the file no longer defines: the moment's own
        s.curves.clear();
        assert_eq!(get(&s, "pages").curve, None);
    }

    #[test]
    fn switches_follow_parents_and_settings() {
        let mut s = with(&[("island", "off"), ("shine", "on")]);
        assert!(!get(&s, "bump").on);
        assert!(get(&s, "shine").on, "a child's own on wins");
        assert!(get(&s, "pages").on);
        s.content_motion = false;
        assert!(!get(&s, "text").on && !get(&s, "notifications").on);
        s.animations.insert("text".into(), "on".into());
        assert!(get(&s, "text").on);
        s.springy = false;
        s.page_transition = 1;
        assert_eq!(get(&s, "island").style, "smooth");
        assert_eq!(get(&s, "pages").style, "fade");
        assert_eq!(get(&s, "bump").style, "100%");
    }

    #[test]
    fn slice_scales_by_global() {
        let s = with(&[("global", "on, 2"), ("bump", "on, 0.5, , 50%")]);
        let (scale, m) = slice(&s);
        assert_eq!(scale, 2.0);
        assert_eq!(m["bump"]["k"], json!(0.25));
        assert_eq!(m["bump"]["strength"], json!(0.5));
        assert_eq!(m["island"]["k"], json!(1.0));
        let (scale, _) = slice(&with(&[("global", "off")]));
        assert_eq!(scale, 0.0);
    }

    #[test]
    fn switching_keeps_the_rest_of_the_line() {
        let mut map = BTreeMap::new();
        map.insert("pages".to_string(), "on, 0.8, soft, fade".to_string());
        assert!(set_on(&mut map, "Pages", false));
        assert_eq!(map["pages"], "off, 0.8, soft, fade");
        assert!(set_on(&mut map, "bump", false));
        assert_eq!(map["bump"], "off");
        assert!(!set_on(&mut map, "nope", true));
        let curves = BTreeMap::new();
        assert!(set_line(&mut map, &curves, "bump", "on, 1, mine").is_err());
        assert!(set_line(&mut map, &curves, "bump", "").is_ok());
        assert!(!map.contains_key("bump"));
    }

    #[test]
    fn bezier_curves() {
        assert_eq!(parse_bezier("0.05, 0.9, 0.1, 1.05").unwrap(), [0.05, 0.9, 0.1, 1.05]);
        assert!(parse_bezier("0.05, 0.9, 0.1").is_err());
        assert!(parse_bezier("1.5, 0, 0, 1").is_err());
        assert!(parse_bezier("a, b, c, d").is_err());
        assert!(valid_curve_name("linear").is_err());
        assert!(valid_curve_name("my-curve_2").is_ok());
    }

    #[test]
    fn normalize_drops_what_it_cant_read() {
        let mut map = BTreeMap::new();
        map.insert("Bump".to_string(), "OFF".to_string());
        map.insert("nope".to_string(), "on".to_string());
        map.insert("pages".to_string(), "on, 99".to_string());
        normalize(&mut map);
        assert_eq!(map.len(), 1);
        assert_eq!(map["bump"], "off");
    }
}
