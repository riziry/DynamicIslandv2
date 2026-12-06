//! The key reference in `docs/config.md`, generated from `schema.rs` (and the defaults in
//! `AppSettings::default()`), so the documentation can't drift from the code.
//!
//! The reference sits between two markers in docs/config.md; the prose around it is hand-written.
//! `cargo test config_reference_is_current` fails when the file is out of date;
//! `FLUX_WRITE_DOCS=1 cargo test config_reference_is_current` rewrites it.

use super::format_value;
use super::schema::{Kind, KEYS, SECTIONS, THEME_COLORS};
use crate::motion::{Styles, BUILTIN_CURVES, MOMENTS};
use crate::store::{AppSettings, DEFAULT_HOTKEYS};
use serde_json::Value;
use std::path::PathBuf;

const BEGIN: &str = "<!-- BEGIN GENERATED REFERENCE (src/config/docs.rs) -->";
const END: &str = "<!-- END GENERATED REFERENCE -->";

/// Markdown table cells: a `|` would end the cell.
fn cell(s: &str) -> String {
    s.replace('|', "\\|")
}

fn values_of(kind: Kind) -> String {
    match kind {
        Kind::Bool => "`true` · `false`".to_string(),
        Kind::Int => "whole number".to_string(),
        Kind::Float => "number".to_string(),
        Kind::Str => "text".to_string(),
        Kind::Enum(names) => names.iter().map(|n| format!("`{}`", n)).collect::<Vec<_>>().join(" · "),
        Kind::List => "comma-separated list".to_string(),
    }
}

fn default_of(kind: Kind, v: Option<&Value>) -> String {
    let text = v.map(|v| format_value(kind, v)).unwrap_or_default();
    if text.is_empty() {
        "*(empty)*".to_string()
    } else if text.chars().count() > 40 {
        "*(built-in text)*".to_string()
    } else {
        format!("`{}`", cell(&text))
    }
}

/// The generated part of docs/config.md.
pub fn reference() -> String {
    let defaults = match serde_json::to_value(AppSettings::default()) {
        Ok(Value::Object(o)) => o,
        _ => Default::default(),
    };
    let mut out = String::new();
    for (section, about) in SECTIONS {
        out.push_str(&format!("\n### `{}`\n\n{}.\n\n", section, about));
        match *section {
            "hotkeys" => {
                out.push_str("| Key | Default | Action |\n|---|---|---|\n");
                for (id, def, label) in DEFAULT_HOTKEYS {
                    out.push_str(&format!("| `{}` | `{}` | {} |\n", id, def, cell(label)));
                }
            }
            "commands" => {
                out.push_str("None at first: each line is `name = what to run`. See [Your own commands](#your-own-commands).\n");
            }
            "animations" => {
                out.push_str("Nothing set at first: every moment plays as designed. Each line is `name = on|off, pace, curve, style`; see [Animations](#animations).

");
                out.push_str("| Moment | Under | Curve | Style | What moves |
|---|---|---|---|---|
");
                for m in MOMENTS {
                    let styles = match m.styles {
                        Styles::None => "—".to_string(),
                        Styles::Words(w) => w.iter().map(|n| format!("`{}`", n)).collect::<Vec<_>>().join(" · "),
                        Styles::Percent => "strength, `100%`".to_string(),
                    };
                    out.push_str(&format!(
                        "| `{}` | {} | {} | {} | {} |
",
                        m.name,
                        m.parent.map(|p| format!("`{}`", p)).unwrap_or_else(|| "—".to_string()),
                        if m.curve { "yes" } else { "—" },
                        styles,
                        cell(m.doc)
                    ));
                }
                out.push_str("
Curves by name:

| Curve | Feel |
|---|---|
");
                for (name, about) in BUILTIN_CURVES {
                    out.push_str(&format!("| `{}` | {} |
", name, cell(about)));
                }
            }
            "curves" => {
                out.push_str("None at first: each line is `name = x1, y1, x2, y2`. See [Animations](#animations).
");
            }
            "theme" => {
                out.push_str("| Key | Default | Color |\n|---|---|---|\n");
                for (name, about) in THEME_COLORS {
                    out.push_str(&format!("| `{}` | *(the palette's)* | {} |\n", name, cell(about)));
                }
            }
            _ => {
                out.push_str("| Key | Values | Default | What it does |\n|---|---|---|---|\n");
                for k in KEYS.iter().filter(|k| k.section == *section) {
                    out.push_str(&format!(
                        "| `{}` | {} | {} | {} |\n",
                        k.name,
                        values_of(k.kind),
                        default_of(k.kind, defaults.get(k.field)),
                        cell(k.doc)
                    ));
                }
            }
        }
    }
    out
}

fn doc_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs").join("config.md")
}

/// docs/config.md with its reference replaced by a fresh one.
fn with_fresh_reference(doc: &str) -> Option<String> {
    let start = doc.find(BEGIN)? + BEGIN.len();
    let end = doc[start..].find(END)? + start;
    let nl = if doc.contains("\r\n") { "\r\n" } else { "\n" };
    let fresh = reference().replace('\n', nl);
    Some(format!("{}{}{}{}", &doc[..start], fresh, nl, &doc[end..]))
}

#[test]
fn config_reference_is_current() {
    let path = doc_path();
    let doc = std::fs::read_to_string(&path).expect("docs/config.md");
    let fresh = with_fresh_reference(&doc).expect("docs/config.md has no reference markers");
    if std::env::var("FLUX_WRITE_DOCS").as_deref() == Ok("1") {
        std::fs::write(&path, &fresh).unwrap();
        return;
    }
    // line endings follow git's checkout settings: compare the text, not them
    let norm = |s: &str| s.replace("\r\n", "\n");
    assert!(
        norm(&doc) == norm(&fresh),
        "docs/config.md is out of date with src/config/schema.rs: run `FLUX_WRITE_DOCS=1 cargo test config_reference_is_current`"
    );
}

#[test]
fn every_section_and_key_is_documented() {
    let r = reference();
    for (section, _) in SECTIONS {
        assert!(r.contains(&format!("### `{}`", section)), "{}", section);
    }
    for k in KEYS {
        assert!(r.contains(&format!("| `{}` |", k.name)), "{}", k.path());
    }
    for m in MOMENTS {
        assert!(r.contains(&format!("| `{}` |", m.name)), "animations:{}", m.name);
    }
}
