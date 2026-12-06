//! The user's config file, `%APPDATA%\FluxIsland\fluxisland.conf`: a hand-editable,
//! Hyprland-style text file that the island reloads as soon as it is saved.
//!
//! - `schema.rs` lists every key (section, name, type, the settings field it sets, its comment).
//! - `parse.rs` reads the syntax: sections, `section:key` lines, `$variables`, `source = file`.
//! - `template.rs` writes the first, fully commented file (from the current settings).
//! - `watch.rs` notices the file (or a sourced one) changing and asks for a reload.
//! - `docs.rs` (tests only) generates the key reference in docs/config.md from the schema.
//!
//! How it fits with settings.json: settings.json still holds everything (also the app's own state,
//! like window positions and launch counts). On load, the config file's values are laid over it.
//! When the app changes a setting itself (the Settings window, the tray, `--ipc set`), the new value
//! is written back into the config file too, on the line that set it (or into its section), so the
//! file stays the place to look. The app writes back only values *it* changed since the file was
//! last read, so an edit in the file is never overwritten by an old value.

#[cfg(test)]
mod docs;
pub mod parse;
pub mod schema;
mod template;
pub mod watch;

use crate::app_info::{data_dir, log_write};
use crate::store::{AppSettings, DEFAULT_HOTKEYS};
use parse::{parse_file, quote_if_needed, value_span, Parsed};
use schema::{Kind, KEYS, THEME_COLORS};
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const FILE_NAME: &str = "fluxisland.conf";

pub fn config_path() -> PathBuf {
    data_dir().join(FILE_NAME)
}

#[derive(Default)]
struct Inner {
    /// `section:key` → the value (as the file would write it) the file and the app last agreed on.
    snapshot: HashMap<String, String>,
    /// `section:key` → the file and lines (first, last) that set it last.
    origins: HashMap<String, (PathBuf, usize, usize)>,
    problems: Vec<String>,
}

pub struct Config {
    pub path: PathBuf,
    inner: RefCell<Inner>,
    /// Files to watch and their last seen modification times, shared with the watcher thread.
    pub watch: Arc<Mutex<watch::WatchList>>,
}

impl Config {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            inner: RefCell::new(Inner::default()),
            watch: Arc::new(Mutex::new(watch::WatchList::default())),
        }
    }

    /// Problems found the last time the file was read ("line 12: unknown key `scal`").
    pub fn problems(&self) -> Vec<String> {
        self.inner.borrow().problems.clone()
    }

    /// Reads the file (writing the first one from `s` if there is none yet) and lays its values
    /// over `s`. Returns the problems found.
    pub fn load(&self, s: &mut AppSettings) -> Vec<String> {
        if !self.path.exists() {
            let text = template::render(s);
            if let Err(e) = write_text(&self.path, &text) {
                log_write(&format!("config: can't write {}: {}", self.path.display(), e));
            }
        }
        let parsed = parse_file(&self.path);
        let mut problems: Vec<String> =
            parsed.problems.iter().map(|p| p.describe(&self.path)).collect();

        let mut obj = match serde_json::to_value(&*s) {
            Ok(Value::Object(o)) => o,
            _ => Map::new(),
        };
        // commands can be bound in `hotkeys` before or after they're defined: know them all first
        let mut file_only = FileOnly {
            command_names: parsed
                .entries
                .iter()
                .filter_map(|e| e.path.strip_prefix("commands:").map(|n| n.to_ascii_lowercase()))
                .collect(),
            // the same for curves: an animations line may use one defined further down
            curve_names: parsed
                .entries
                .iter()
                .filter_map(|e| {
                    let name = e.path.strip_prefix("curves:")?;
                    (crate::motion::valid_curve_name(name).is_ok()
                        && crate::motion::parse_bezier(&e.value).is_ok())
                    .then(|| name.to_ascii_lowercase())
                })
                .collect(),
            ..Default::default()
        };
        for e in &parsed.entries {
            if let Err(msg) = apply_entry(&mut obj, &mut file_only, &e.path, &e.value) {
                let p = parse::Problem { file: e.file.clone(), line: e.line, msg };
                problems.push(p.describe(&self.path));
            }
        }
        match serde_json::from_value::<AppSettings>(Value::Object(obj)) {
            Ok(mut updated) => {
                updated.normalize();
                updated.color_overrides = file_only.colors;
                updated.commands = file_only.commands;
                updated.command_hotkeys = file_only.command_hotkeys;
                updated.curves = file_only.curves;
                *s = updated;
            }
            Err(e) => problems.push(format!("couldn't apply the values: {}", e)),
        }

        for p in &problems {
            log_write(&format!("config: {}", p));
        }
        let mut inner = self.inner.borrow_mut();
        inner.snapshot = snapshot_of(s);
        inner.origins = origins_of(&parsed);
        inner.problems = problems.clone();
        drop(inner);
        self.remember_files(&parsed);
        problems
    }

    /// Writes the values the app changed since the file was last read (or synced) back into it.
    pub fn sync(&self, s: &AppSettings) {
        let now = snapshot_of(s);
        let edits: Vec<(String, String)> = {
            let inner = self.inner.borrow();
            let mut v: Vec<(String, String)> = now
                .iter()
                .filter(|(k, val)| inner.snapshot.get(*k) != Some(*val))
                .map(|(k, val)| (k.clone(), val.clone()))
                .collect();
            v.sort();
            v
        };
        if edits.is_empty() {
            return;
        }
        if let Err(e) = self.write_edits(&edits) {
            log_write(&format!("config: can't update {}: {}", self.path.display(), e));
            return;
        }
        let parsed = parse_file(&self.path);
        let mut inner = self.inner.borrow_mut();
        for (k, v) in edits {
            inner.snapshot.insert(k, v);
        }
        inner.origins = origins_of(&parsed);
        drop(inner);
        self.remember_files(&parsed);
    }

    fn write_edits(&self, edits: &[(String, String)]) -> std::io::Result<()> {
        let origins = self.inner.borrow().origins.clone();
        // file → its lines, loaded as needed
        let mut files: HashMap<PathBuf, (Vec<String>, bool)> = HashMap::new();
        let load = |p: &Path, files: &mut HashMap<PathBuf, (Vec<String>, bool)>| {
            files.entry(p.to_path_buf()).or_insert_with(|| {
                let raw = fs::read_to_string(p).unwrap_or_default();
                let crlf = raw.contains("\r\n");
                let raw = raw.trim_start_matches('\u{feff}');
                (raw.lines().map(str::to_string).collect(), crlf)
            });
        };
        let mut appended: Vec<(String, String)> = Vec::new();
        // Lines of one file are replaced bottom-up, so a """ text growing or shrinking doesn't
        // move the lines of the edits still to come.
        let mut in_place: Vec<(&String, &String, &(PathBuf, usize, usize))> = Vec::new();
        for (path, val) in edits {
            match origins.get(path) {
                Some(o) => in_place.push((path, val, o)),
                None => appended.push((path.clone(), quote_if_needed(val))),
            }
        }
        in_place.sort_by(|a, b| (&b.2 .0, b.2 .1).cmp(&(&a.2 .0, a.2 .1)));
        for (path, val, (file, line, end)) in in_place {
            let written = quote_if_needed(val);
            let name = path.split(':').nth(1).unwrap_or("");
            load(file, &mut files);
            let lines = &mut files.get_mut(file).unwrap().0;
            let replaced = lines.get(*line).and_then(|l| {
                let key_ok = parse::strip_comment(l)
                    .split_once('=')
                    .map(|(k, _)| k.trim().to_ascii_lowercase().ends_with(name))
                    .unwrap_or(false);
                let (a, b) = value_span(l).filter(|_| key_ok)?;
                let gap = if a == b && !l[..a].ends_with(' ') { " " } else { "" };
                // a """ text ends lines below: its closing line goes with it (nothing follows it)
                let rest = if end > line { "" } else { &l[b..] };
                Some(format!("{}{}{}{}", &l[..a], gap, written, rest))
            });
            match replaced {
                Some(new) if *end < lines.len() => {
                    lines.splice(*line..=*end, new.split('\n').map(str::to_string));
                }
                _ => appended.push((path.clone(), written)),
            }
        }
        if !appended.is_empty() {
            load(&self.path, &mut files);
            let lines = &mut files.get_mut(&self.path).unwrap().0;
            for (path, written) in appended {
                let (section, name) = path.split_once(':').unwrap_or(("", &path));
                insert_into_section(lines, section, &format!("{} = {}", name, written));
            }
        }
        for (file, (lines, crlf)) in files {
            let nl = if crlf { "\r\n" } else { "\n" };
            let mut text = lines.join(nl);
            text.push_str(nl);
            write_text(&file, &text)?;
        }
        Ok(())
    }

    fn remember_files(&self, parsed: &Parsed) {
        if let Ok(mut w) = self.watch.lock() {
            w.set_files(&parsed.files);
        }
    }
}

/// Puts `line` at the end of the top-level `section { … }` block, or adds the block at the end.
fn insert_into_section(lines: &mut Vec<String>, section: &str, line: &str) {
    let mut depth = 0i32;
    let mut open_at: Option<usize> = None;
    let mut in_text = false; // inside a """ text, where { and } are just characters
    for i in 0..lines.len() {
        let code = parse::strip_comment(&lines[i]).trim().to_string();
        if in_text {
            in_text = lines[i].trim() != "\"\"\"";
            continue;
        }
        if code.ends_with("= \"\"\"") || code.ends_with("=\"\"\"") {
            in_text = true;
            continue;
        }
        if let Some(name) = code.strip_suffix('{') {
            if depth == 0 && name.trim().eq_ignore_ascii_case(section) {
                open_at = Some(i);
            }
            depth += 1;
        } else if code == "}" {
            depth -= 1;
            if depth == 0 && open_at.is_some() {
                let new: Vec<String> = indent_first(line);
                lines.splice(i..i, new);
                return;
            }
        }
    }
    if lines.last().map(|l| !l.trim().is_empty()).unwrap_or(false) {
        lines.push(String::new());
    }
    lines.push(format!("{} {{", section));
    lines.extend(indent_first(line));
    lines.push("}".to_string());
}

/// The lines of `key = value` inside a section: the first indented, the rest of a """ text as is.
fn indent_first(line: &str) -> Vec<String> {
    line.split('\n')
        .enumerate()
        .map(|(i, l)| if i == 0 { format!("    {}", l) } else { l.to_string() })
        .collect()
}

/// What only the config file sets (it isn't kept in settings.json): read fresh on every load, so
/// a line taken out of the file is gone.
#[derive(Default)]
struct FileOnly {
    /// `theme { … }`: color name → #aarrggbb
    colors: HashMap<String, String>,
    /// `commands { … }`: name → what to run
    commands: std::collections::BTreeMap<String, String>,
    /// `hotkeys { <command name> = keys }`
    command_hotkeys: std::collections::BTreeMap<String, String>,
    /// every command the file defines (hotkeys may name one before its line)
    command_names: std::collections::HashSet<String>,
    /// `curves { … }`: name → cubic Bézier
    curves: std::collections::BTreeMap<String, [f64; 4]>,
    /// every curve the file defines (animations may name one before its line)
    curve_names: std::collections::HashSet<String>,
}

/// A command name the island already uses for something (a hotkey action, a Home tile).
fn reserved_name(name: &str) -> bool {
    DEFAULT_HOTKEYS.iter().any(|(id, _, _)| id.eq_ignore_ascii_case(name))
        || crate::features::pages::HOME_SHORTCUT_CATALOG.iter().any(|(id, _, _)| id.eq_ignore_ascii_case(name))
}

/// Reads a hotkey's keys: "" (none) or a combination the hotkey service understands.
fn hotkey_combo(raw: &str) -> Result<String, String> {
    let combo = raw.trim();
    if !combo.is_empty()
        && !combo.eq_ignore_ascii_case("none")
        && crate::services::hotkeys::parse_hotkey(combo).is_none()
    {
        return Err(format!("`{}` isn't a key combination (e.g. Ctrl+Alt+I)", combo));
    }
    Ok(if combo.eq_ignore_ascii_case("none") { String::new() } else { combo.to_string() })
}

/// Sets one `section:key = value` on the settings JSON (or what only the file sets).
fn apply_entry(
    obj: &mut Map<String, Value>,
    file_only: &mut FileOnly,
    path: &str,
    raw: &str,
) -> Result<(), String> {
    let (section, name) = path.split_once(':').unwrap_or(("", path));
    let colors = &mut file_only.colors;
    match section {
        "commands" => {
            if name.is_empty()
                || name.len() > 32
                || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err(format!("`{}` can't be a command's name (letters, digits, - and _)", name));
            }
            if reserved_name(name) {
                return Err(format!("`{}` is taken by the island itself: pick another name", name));
            }
            let line = raw.trim();
            if !line.is_empty() {
                file_only.commands.insert(name.to_ascii_lowercase(), line.to_string());
            }
            Ok(())
        }
        "curves" => {
            crate::motion::valid_curve_name(name)?;
            if raw.trim().is_empty() {
                return Ok(());
            }
            let b = crate::motion::parse_bezier(raw)?;
            file_only.curves.insert(name.to_ascii_lowercase(), b);
            Ok(())
        }
        "animations" => {
            let m = crate::motion::find(name).ok_or_else(|| crate::motion::unknown_moment(name))?;
            let names = &file_only.curve_names;
            // empty = nothing set here: the moment takes its parent's values
            let line = if raw.trim().is_empty() {
                None
            } else {
                Some(crate::motion::Spec::parse(m, raw, &|c| names.contains(c))?.to_line())
            };
            let map = obj.entry("Animations").or_insert_with(|| Value::Object(Map::new()));
            if let Value::Object(map) = map {
                match line {
                    Some(l) => map.insert(m.name.to_string(), Value::String(l)),
                    None => map.remove(m.name),
                };
            }
            Ok(())
        }
        "theme" => {
            if !THEME_COLORS.iter().any(|(n, _)| *n == name) {
                let all: Vec<&str> = THEME_COLORS.iter().map(|(n, _)| *n).collect();
                return Err(format!("unknown color `{}` (one of: {})", name, all.join(", ")));
            }
            if raw.trim().is_empty() {
                return Ok(()); // empty = the palette's own
            }
            let hex = parse_color(raw).ok_or_else(|| format!("`{}` isn't a color", raw))?;
            colors.insert(name.to_string(), hex);
            Ok(())
        }
        "hotkeys" => {
            // one of your commands
            if !DEFAULT_HOTKEYS.iter().any(|(id, _, _)| id.eq_ignore_ascii_case(name))
                && file_only.command_names.contains(&name.to_ascii_lowercase())
            {
                let combo = hotkey_combo(raw)?;
                if !combo.is_empty() {
                    file_only.command_hotkeys.insert(name.to_ascii_lowercase(), combo);
                }
                return Ok(());
            }
            if !DEFAULT_HOTKEYS.iter().any(|(id, _, _)| id.eq_ignore_ascii_case(name)) {
                let all: Vec<&str> = DEFAULT_HOTKEYS.iter().map(|(id, _, _)| *id).collect();
                return Err(format!(
                    "unknown hotkey action `{}` (one of: {}, or one of your commands)",
                    name,
                    all.join(", ")
                ));
            }
            let id = DEFAULT_HOTKEYS
                .iter()
                .find(|(id, _, _)| id.eq_ignore_ascii_case(name))
                .map(|(id, _, _)| *id)
                .unwrap_or(name);
            let combo = hotkey_combo(raw)?;
            let map = obj
                .entry("Hotkeys")
                .or_insert_with(|| Value::Object(Map::new()));
            if let Value::Object(m) = map {
                m.insert(id.to_string(), Value::String(combo));
            }
            Ok(())
        }
        _ => {
            let key = schema::find(section, name).ok_or_else(|| {
                if schema::SECTIONS.iter().any(|(s, _)| *s == section) {
                    format!("unknown key `{}` in `{}`", name, section)
                } else {
                    format!("unknown section `{}`", section)
                }
            })?;
            let v = to_json(key.kind, raw)?;
            obj.insert(key.field.to_string(), v);
            Ok(())
        }
    }
}

fn to_json(kind: Kind, raw: &str) -> Result<Value, String> {
    let t = raw.trim();
    match kind {
        Kind::Bool => match t.to_ascii_lowercase().as_str() {
            "true" | "yes" | "on" | "1" => Ok(Value::Bool(true)),
            "false" | "no" | "off" | "0" => Ok(Value::Bool(false)),
            _ => Err(format!("`{}` isn't true or false", t)),
        },
        Kind::Int => t
            .parse::<i64>()
            .map(Value::from)
            .or_else(|_| t.parse::<f64>().map(|f| Value::from(f.round() as i64)))
            .map_err(|_| format!("`{}` isn't a whole number", t)),
        Kind::Float => t
            .parse::<f64>()
            .ok()
            .filter(|f| f.is_finite())
            .map(Value::from)
            .ok_or_else(|| format!("`{}` isn't a number", t)),
        Kind::Str => Ok(Value::String(raw.to_string())),
        Kind::Enum(names) => {
            let norm = |s: &str| s.to_ascii_lowercase().replace(['-', ' '], "_");
            if let Some(i) = names.iter().position(|n| norm(n) == norm(t)) {
                return Ok(Value::from(i as i64));
            }
            match t.parse::<usize>() {
                Ok(i) if i < names.len() => Ok(Value::from(i as i64)),
                _ => Err(format!("`{}` isn't one of: {}", t, names.join(" | "))),
            }
        }
        Kind::List => Ok(Value::Array(
            raw.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| Value::String(s.to_string()))
                .collect(),
        )),
    }
}

/// For `--ipc set section:key value`: the settings.json field and the value as `set_by_name` reads
/// it (an enum name becomes its number). None when `key` has no `section:` (a settings.json name).
pub fn settings_field(key: &str, raw: &str) -> Option<Result<(String, String), String>> {
    let (section, name) = key.split_once(':')?;
    let Some(k) = schema::find(section, name) else {
        return Some(Err(format!("unknown key `{}`", key)));
    };
    Some(to_json(k.kind, raw).and_then(|v| match v {
        Value::Bool(b) => Ok((k.field.to_string(), b.to_string())),
        Value::Number(n) => Ok((k.field.to_string(), n.to_string())),
        Value::String(s) => Ok((k.field.to_string(), s)),
        _ => Err(format!("`{}` (a list) can only be set in the config file", key)),
    }))
}

/// A settings value as the file writes it.
pub fn format_value(kind: Kind, v: &Value) -> String {
    match (kind, v) {
        (Kind::Bool, Value::Bool(b)) => b.to_string(),
        (Kind::Enum(names), Value::Number(n)) => {
            let i = n.as_i64().unwrap_or(0);
            names
                .get(i as usize)
                .map(|s| s.to_string())
                .unwrap_or_else(|| i.to_string())
        }
        (Kind::Float, Value::Number(n)) => {
            let f = n.as_f64().unwrap_or(0.0);
            let r = (f * 10000.0).round() / 10000.0;
            if r.fract() == 0.0 {
                format!("{:.1}", r)
            } else {
                r.to_string()
            }
        }
        (_, Value::Number(n)) => n.to_string(),
        (_, Value::String(s)) => s.clone(),
        (_, Value::Array(a)) => a
            .iter()
            .filter_map(|x| x.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        (_, Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

/// `section:key` → value, for every key the app may write back (all of `KEYS` and the hotkeys).
fn snapshot_of(s: &AppSettings) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Ok(Value::Object(obj)) = serde_json::to_value(s) else {
        return out;
    };
    for k in KEYS {
        if let Some(v) = obj.get(k.field) {
            out.insert(k.path(), format_value(k.kind, v));
        }
    }
    for (id, _, _) in DEFAULT_HOTKEYS {
        let combo = s.hotkeys.get(*id).cloned().unwrap_or_default();
        out.insert(format!("hotkeys:{}", id.to_ascii_lowercase()), combo);
    }
    // every moment, "" when nothing sets it: switching one back to "nothing set" (Settings → Reset)
    // then empties its line in the file instead of leaving the old value there
    for m in crate::motion::MOMENTS {
        let line = s.animations.get(m.name).cloned().unwrap_or_default();
        out.insert(format!("animations:{}", m.name), line);
    }
    out
}

fn origins_of(p: &Parsed) -> HashMap<String, (PathBuf, usize, usize)> {
    p.entries
        .iter()
        .map(|e| (e.path.clone(), (e.file.clone(), e.line, e.end_line)))
        .collect()
}

/// `#rgb`, `#rrggbb`, `#aarrggbb`, `rgb(rrggbb)`, `rgba(rrggbbaa)`, `0xaarrggbb` → `#rrggbb` or
/// `#aarrggbb` (the form `theme::Color::hex` reads).
pub fn parse_color(raw: &str) -> Option<String> {
    let t = raw.trim().to_ascii_lowercase();
    let hexok = |h: &str| !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit());
    if let Some(h) = t.strip_prefix('#') {
        return match h.len() {
            3 if hexok(h) => {
                let mut s = String::from("#");
                for c in h.chars() {
                    s.push(c);
                    s.push(c);
                }
                Some(s)
            }
            6 | 8 if hexok(h) => Some(format!("#{}", h)),
            _ => None,
        };
    }
    if let Some(h) = t.strip_prefix("0x") {
        return (h.len() == 8 && hexok(h)).then(|| format!("#{}", h));
    }
    let inner = t
        .strip_prefix("rgba(")
        .or_else(|| t.strip_prefix("rgb("))
        .and_then(|r| r.strip_suffix(')'))?;
    let h = inner.trim();
    match h.len() {
        6 if hexok(h) => Some(format!("#{}", h)),
        // Hyprland's rgba() is RRGGBBAA; Color::hex reads AARRGGBB
        8 if hexok(h) => Some(format!("#{}{}", &h[6..8], &h[0..6])),
        _ => None,
    }
}

fn write_text(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("conf.tmp");
    fs::write(&tmp, text.as_bytes())?;
    fs::rename(&tmp, path).or_else(|_| {
        let r = fs::write(path, text.as_bytes());
        let _ = fs::remove_file(&tmp);
        r
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_conf(name: &str, text: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("di-conf-test-{}-{}", name, std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let p = dir.join(FILE_NAME);
        fs::write(&p, text).unwrap();
        p
    }

    #[test]
    fn values_are_laid_over_the_settings() {
        let p = temp_conf(
            "load",
            "island {\n  scale = 1.5\n  visibility = auto_hide\n}\nappearance:style = notch\npages:hidden = games, ai\nhotkeys:toggle = Ctrl+Shift+Space\ntheme {\n  accent = rgba(ff000080)\n}\n",
        );
        let c = Config::new(p);
        let mut s = AppSettings::default();
        let problems = c.load(&mut s);
        assert!(problems.is_empty(), "{:?}", problems);
        assert_eq!(s.scale, 1.5);
        assert_eq!(s.visibility, 2);
        assert_eq!(s.style, 1);
        assert_eq!(s.hidden_pages, vec!["games".to_string(), "ai".to_string()]);
        assert_eq!(s.hotkeys.get("toggle").map(String::as_str), Some("Ctrl+Shift+Space"));
        assert_eq!(s.color_overrides.get("accent").map(String::as_str), Some("#80ff0000"));
    }

    #[test]
    fn bad_lines_are_reported_and_skipped() {
        let p = temp_conf("bad", "island {\n  scal = 2\n  scale = big\n}\nclock:24h = maybe\n");
        let c = Config::new(p);
        let mut s = AppSettings::default();
        let problems = c.load(&mut s);
        assert_eq!(problems.len(), 3, "{:?}", problems);
        assert!(problems[0].starts_with("line 2: unknown key `scal`"));
        assert_eq!(s.scale, 1.0);
    }

    #[test]
    fn app_changes_are_written_back_in_place_and_user_edits_survive() {
        let p = temp_conf(
            "sync",
            "# mine\nisland {\n    scale = 1.5   # big\n}\nclock {\n    24h = true\n}\n",
        );
        let c = Config::new(p.clone());
        let mut s = AppSettings::default();
        c.load(&mut s);

        // the app changes scale and a key the file doesn't have yet
        s.scale = 1.25;
        s.clock_seconds = true;
        // meanwhile the user edits 24h in the file: the app must not put its old value back
        let edited = fs::read_to_string(&p).unwrap().replace("24h = true", "24h = false");
        fs::write(&p, edited).unwrap();
        c.sync(&s);

        let text = fs::read_to_string(&p).unwrap();
        assert!(text.contains("    scale = 1.25   # big"), "{}", text);
        assert!(text.contains("    24h = false"), "{}", text);
        assert!(text.contains("clock {\n    24h = false\n    seconds = true\n}"), "{}", text);
        assert!(text.starts_with("# mine\n"));
    }

    #[test]
    fn the_first_file_reads_back_as_the_same_settings() {
        let dir = std::env::temp_dir().join(format!("di-conf-test-tpl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let p = dir.join(FILE_NAME);
        let mut s = AppSettings::default();
        s.user_name = "Alex # the \"great\"".into();
        s.page_order = vec!["media".into(), "home".into()];
        s.normalize();
        let before = serde_json::to_value(&s).unwrap();
        let c = Config::new(p.clone());
        let mut s2 = s.clone();
        let problems = c.load(&mut s2);
        assert!(problems.is_empty(), "{:?}", problems);
        assert!(p.exists());
        assert_eq!(serde_json::to_value(&s2).unwrap(), before);
    }

    #[test]
    fn long_texts_read_and_write_as_triple_quoted_blocks() {
        let p = temp_conf(
            "multi",
            "ai {\n    system_prompt = \"\"\"\n# Rules\n  keep } this\n\"\"\"\n    effort = high\n}\nclock {\n    24h = true\n}\n",
        );
        let c = Config::new(p.clone());
        let mut s = AppSettings::default();
        assert!(c.load(&mut s).is_empty());
        assert_eq!(s.system_prompt, "# Rules\n  keep } this");
        assert_eq!(s.effort, "high");

        // a longer prompt and a key below it change together: both land on their own lines
        s.system_prompt = "one\n\ntwo\nthree".into();
        s.clock_24h = false;
        c.sync(&s);
        let text = fs::read_to_string(&p).unwrap();
        assert_eq!(
            text,
            "ai {\n    system_prompt = \"\"\"\none\n\ntwo\nthree\n\"\"\"\n    effort = high\n}\nclock {\n    24h = false\n}\n"
        );
        let mut s2 = AppSettings::default();
        assert!(c.load(&mut s2).is_empty());
        assert_eq!(s2.system_prompt, "one\n\ntwo\nthree");

        // and back to one line
        s2.system_prompt = "short".into();
        c.sync(&s2);
        let text = fs::read_to_string(&p).unwrap();
        assert!(text.starts_with("ai {\n    system_prompt = short\n    effort = high\n}"), "{}", text);
    }

    #[test]
    fn new_keys_go_into_their_section_past_braces_in_long_texts() {
        let mut lines: Vec<String> = "ai {\n    system_prompt = \"\"\"\nfn x() {\n}\n\"\"\"\n}\nclock {\n}"
            .lines()
            .map(str::to_string)
            .collect();
        insert_into_section(&mut lines, "ai", "effort = low");
        insert_into_section(&mut lines, "clock", "seconds = true");
        assert_eq!(
            lines.join("\n"),
            "ai {\n    system_prompt = \"\"\"\nfn x() {\n}\n\"\"\"\n    effort = low\n}\nclock {\n    seconds = true\n}"
        );
    }

    #[test]
    fn your_commands() {
        let text = r#"hotkeys {
    GitHub = Ctrl+Alt+G
    nothing = Ctrl+Alt+1
}
commands {
    GitHub = https://github.com/#readme
    code = "C:\Program Files\Microsoft VS Code\Code.exe" --new-window
    app = "C:\Program Files\App\app.exe"
    update-all = >winget upgrade --all   # in a terminal
    toggle = notepad.exe
    bad!name = notepad.exe
    empty =
}
"#;
        let p = temp_conf("commands", text);
        let c = Config::new(p.clone());
        let mut s = AppSettings::default();
        let problems = c.load(&mut s);
        assert_eq!(problems.len(), 3, "{:?}", problems);
        assert!(problems[0].contains("unknown hotkey action `nothing`"), "{:?}", problems);
        assert!(problems[1].contains("taken by the island"), "{:?}", problems);
        assert!(problems[2].contains("can't be a command's name"), "{:?}", problems);
        let got: Vec<(&str, &str)> = s.commands.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        assert_eq!(
            got,
            vec![
                ("app", r"C:\Program Files\App\app.exe"),
                ("code", r#""C:\Program Files\Microsoft VS Code\Code.exe" --new-window"#),
                ("github", "https://github.com/#readme"),
                ("update-all", ">winget upgrade --all"),
            ]
        );
        assert_eq!(s.command_hotkeys.get("github").map(String::as_str), Some("Ctrl+Alt+G"));
        // nothing of them goes into settings.json
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("winget"));

        // the first file written from these settings reads back the same
        let p2 = temp_conf("commands-template", &template::render(&s));
        let mut s2 = AppSettings::default();
        let problems = Config::new(p2).load(&mut s2);
        assert!(problems.is_empty(), "{:?}", problems);
        assert_eq!(s2.commands, s.commands);
        assert_eq!(s2.command_hotkeys, s.command_hotkeys);

        // taken out of the file: gone on the next load
        fs::write(&p, "island {\n  scale = 1.2\n}\n").unwrap();
        c.load(&mut s);
        assert!(s.commands.is_empty() && s.command_hotkeys.is_empty());
    }

    #[test]
    fn animation_moments_and_curves() {
        let text = r#"animations {
    bump = off                    # no nudge for notes
    pages = on, 0.8, snappy, fade # a curve defined further down
    island = on, , bounce
    hover = on, 1, bounce
    nope = on
}
curves {
    snappy = 0.05, 0.9, 0.1, 1.05
    linear = 0, 0, 1, 1
    broken = 1, 2
}
"#;
        let p = temp_conf("anims", text);
        let c = Config::new(p.clone());
        let mut s = AppSettings::default();
        let problems = c.load(&mut s);
        assert_eq!(problems.len(), 4, "{:?}", problems);
        assert!(problems[0].contains("keeps its own motion"), "{:?}", problems);
        assert!(problems[1].contains("unknown animation `nope`"), "{:?}", problems);
        assert!(problems[2].contains("built-in curve"), "{:?}", problems);
        assert!(problems[3].contains("four numbers"), "{:?}", problems);
        assert_eq!(s.animations.get("bump").map(String::as_str), Some("off"));
        assert_eq!(s.animations.get("pages").map(String::as_str), Some("on, 0.8, snappy, fade"));
        assert_eq!(s.animations.get("island").map(String::as_str), Some("on, , bounce"));
        assert!(!s.animations.contains_key("hover"));
        assert_eq!(s.curves.get("snappy"), Some(&[0.05, 0.9, 0.1, 1.05]));
        assert_eq!(s.curves.len(), 1);

        // the Settings window switches bump back on: its line changes in place
        crate::motion::set_on(&mut s.animations, "bump", true);
        crate::motion::set_on(&mut s.animations, "shine", false);
        c.sync(&s);
        let written = fs::read_to_string(&p).unwrap();
        assert!(written.contains("    bump = on                    # no nudge for notes"), "{}", written);
        assert!(written.contains("    shine = off\n}"), "{}", written);

        // Reset: every line it set is emptied, so the next load leaves them to their parents
        s.animations.clear();
        c.sync(&s);
        let mut s2 = AppSettings::default();
        let problems = c.load(&mut s2);
        assert_eq!(problems.len(), 4, "{:?}", problems);
        assert!(!s2.animations.contains_key("bump") && !s2.animations.contains_key("pages"), "{:?}", s2.animations);

        // the first file written from these settings reads back the same, curves included
        s.animations.insert("pages".into(), "on, 0.8, snappy, fade".into());
        let p2 = temp_conf("anims-template", &template::render(&s));
        let mut s3 = AppSettings::default();
        let problems = Config::new(p2).load(&mut s3);
        assert!(problems.is_empty(), "{:?}", problems);
        assert_eq!(s3.animations, s.animations);
        assert_eq!(s3.curves, s.curves);
    }

    #[test]
    fn colors() {
        assert_eq!(parse_color("#abc").as_deref(), Some("#aabbcc"));
        assert_eq!(parse_color("rgb(7AA2F7)").as_deref(), Some("#7aa2f7"));
        assert_eq!(parse_color("0xff112233").as_deref(), Some("#ff112233"));
        assert_eq!(parse_color("blue"), None);
    }
}

/// Renders the first config file from the real settings.json (read only) into FLUX_TEMPLATE_OUT and
/// checks it reads back as the same settings: `cargo test real_settings -- --ignored`.
#[cfg(test)]
mod real_data {
    use super::*;

    #[test]
    #[ignore]
    fn real_settings_round_trip() {
        let src = std::env::var_os("APPDATA").map(PathBuf::from).unwrap()
            .join("FluxIsland").join("settings.json");
        let mut s: AppSettings = crate::store::read_json(&src).expect("settings.json");
        s.normalize();
        let out = PathBuf::from(std::env::var("FLUX_TEMPLATE_OUT").expect("FLUX_TEMPLATE_OUT"));
        let _ = fs::remove_file(&out);
        let before = serde_json::to_value(&s).unwrap();
        let c = Config::new(out.clone());
        let problems = c.load(&mut s);
        assert!(problems.is_empty(), "{:?}", problems);
        let after = serde_json::to_value(&s).unwrap();
        let (b, a) = (before.as_object().unwrap(), after.as_object().unwrap());
        let diff: Vec<_> = a.iter().filter(|(k, v)| b.get(*k) != Some(*v)).map(|(k, v)| format!("{}: {} -> {}", k, b[k], v)).collect();
        assert!(diff.is_empty(), "{:#?}", diff);
    }
}

