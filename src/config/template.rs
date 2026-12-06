//! The first config file: every key with the current value and a comment saying what it does.

use super::parse::quote_if_needed;
use super::schema::{KEYS, SECTIONS, THEME_COLORS};
use super::{format_value, FILE_NAME};
use crate::motion::{Styles, BUILTIN_CURVES, MOMENTS};
use crate::store::{AppSettings, DEFAULT_HOTKEYS};
use serde_json::Value;

const HEADER: &str = concat!(
    "# ────────────────────────────────────────────────────────────────────────────\n#  ",
    env!("FLUX_APP_NAME"),
    " — config file\n",
    r#"# ────────────────────────────────────────────────────────────────────────────
#
#  Edit and save: the island picks up the change right away, no restart needed
#  (except appearance:renderer). The Settings window writes its changes here
#  too, on the same lines, so use whichever you like.
#
#  Syntax
#    # comment              a # at the start of a line, or " # " after a value
#    section {              a block of keys …
#        key = value
#    }
#    section:key = value    … or one key on its own line
#    $name = value          a variable; write $name in any value below it
#    source = other.conf    read another file here (relative to this one, ~ = your
#                           user folder); handy for themes you swap
#    "  quoted  "           keeps spaces at the ends, or a " # " inside a value
#
#  Values: true / false (also yes / no, on / off), numbers, words from the list
#  in the comment above the key, text, and comma-separated lists.
#  A line the island can't read is skipped and shown in a short note on the
#  island (the file and line are in error.log too); the rest still applies.
#
#  Delete a line to let the Settings window decide that value again.
#  Run `FluxIsland.exe --ipc config` to reload by hand, `--ipc config open`
#  to open this file.
"#
);

pub fn render(s: &AppSettings) -> String {
    let obj = match serde_json::to_value(s) {
        Ok(Value::Object(o)) => o,
        _ => Default::default(),
    };
    let mut out = String::from(HEADER);
    out.push_str(&format!("#  ({})\n", FILE_NAME));

    for (section, about) in SECTIONS {
        out.push_str(&format!("\n# ── {} ─ {}\n", section, about));
        out.push_str(&format!("{} {{\n", section));
        match *section {
            "hotkeys" => {
                for (id, def, label) in DEFAULT_HOTKEYS {
                    let combo = s.hotkeys.get(*id).map(String::as_str).unwrap_or(def);
                    out.push_str(&format!("    # {} (default {})\n", label, def));
                    out.push_str(&format!("    {} = {}\n", id, combo));
                }
                for (name, combo) in &s.command_hotkeys {
                    out.push_str(&format!("    {} = {}\n", name, combo));
                }
            }
            "commands" => {
                out.push_str("    # What a command runs, read the way the Run dialog (Win+R) reads it:\n");
                out.push_str("    #   a link or a folder        github = https://github.com\n");
                out.push_str("    #   a settings page           display = ms-settings:display\n");
                out.push_str("    #   a program + arguments     notes = notepad.exe C:\\notes.txt\n");
                out.push_str("    #     (quote a path with spaces when arguments follow it:\n");
                out.push_str("    #      code = \"C:\\Program Files\\Microsoft VS Code\\Code.exe\" --new-window)\n");
                out.push_str("    #   >a terminal command       update-all = >winget upgrade --all\n");
                out.push_str("    # Names: letters, digits, - and _. A shortcut: hotkeys { github = Ctrl+Alt+G }\n");
                for (name, line) in &s.commands {
                    out.push_str(&format!("    {} = {}\n", name, quote_if_needed(line)));
                }
            }
            "animations" => render_animations(s, &mut out),
            "curves" => {
                out.push_str("    # Shape one at https://cubic-bezier.com, then use its name in `animations`:
");
                out.push_str("    #   snappy = 0.05, 0.9, 0.1, 1.05
");
                out.push_str("    #   (and in animations: island = on, 1.0, snappy)
");
                for (name, b) in &s.curves {
                    out.push_str(&format!("    {} = {}, {}, {}, {}
", name, b[0], b[1], b[2], b[3]));
                }
            }
            "theme" => {
                out.push_str("    # Uncomment a line to replace that color of the palette; text, cards and\n");
                out.push_str("    # the rest follow from these.\n");
                for (name, about) in THEME_COLORS {
                    let cur = s.color_overrides.get(*name);
                    match cur {
                        Some(c) => out.push_str(&format!("    {} = {}   # {}\n", name, c, about)),
                        None => out.push_str(&format!("    # {} = #rrggbb   # {}\n", name, about)),
                    }
                }
            }
            _ => {
                for k in KEYS.iter().filter(|k| k.section == *section) {
                    let v = obj
                        .get(k.field)
                        .map(|v| format_value(k.kind, v))
                        .unwrap_or_default();
                    out.push_str(&format!("    # {}\n", k.doc));
                    let written = quote_if_needed(&v);
                    if written.is_empty() {
                        out.push_str(&format!("    {} =\n", k.name));
                    } else {
                        out.push_str(&format!("    {} = {}\n", k.name, written));
                    }
                }
            }
        }
        out.push_str("}\n");
    }
    out
}

/// The `animations` section: how a line reads, then every moment (commented out unless set), each
/// under its description, in the tree's order.
fn render_animations(s: &AppSettings, out: &mut String) {
    let curves: Vec<&str> = BUILTIN_CURVES.iter().map(|(n, _)| *n).collect();
    out.push_str("    # name = on|off [, pace [, curve [, style]]]
");
    out.push_str("    #   pace   1.0 = as designed, 0.5 = twice as quick, 2 = twice as long
");
    out.push_str(&format!("    #   curve  {}
", curves.join(" | ")));
    out.push_str("    #          or one of your `curves` (below)
");
    out.push_str("    # A value left out or empty comes from the moment above (in [brackets]):
");
    out.push_str("    # `bump = , 0.6` changes only the pace; `island = on, 1.4` slows the island and
");
    out.push_str("    # everything under it. Uncomment a line to change that moment.
");
    for m in MOMENTS {
        let under = m.parent.map(|p| format!(" [{}]", p)).unwrap_or_default();
        let styles = match m.styles {
            Styles::None => String::new(),
            Styles::Words(w) => format!(" Style: {}.", w.join(" | ")),
            Styles::Percent => " Style: a strength (100% = as designed).".to_string(),
        };
        let curve = if m.curve { "" } else { " No curve: it keeps its own motion." };
        out.push_str(&format!("    #{} {}.{}{}
", under, m.doc, styles, curve));
        match s.animations.get(m.name) {
            Some(line) => out.push_str(&format!("    {} = {}
", m.name, line)),
            None => {
                let example = match m.styles {
                    Styles::None => "on, 1.0".to_string(),
                    Styles::Words(w) => format!("on, 1.0, default, {}", w[0]),
                    Styles::Percent => "on, 1.0, default, 100%".to_string(),
                };
                out.push_str(&format!("    # {} = {}
", m.name, example));
            }
        }
    }
}
