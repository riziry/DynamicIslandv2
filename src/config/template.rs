//! The first config file: every key with the current value and a comment saying what it does.

use super::parse::quote_if_needed;
use super::schema::{KEYS, SECTIONS, THEME_COLORS};
use super::{format_value, FILE_NAME};
use crate::store::{AppSettings, DEFAULT_HOTKEYS};
use serde_json::Value;

const HEADER: &str = concat!(
    "# ────────────────────────────────────────────────────────────────────────────\n#  ",
    env!("DI_APP_NAME"),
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
#  Run `DynamicIsland.exe --ipc config` to reload by hand, `--ipc config open`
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
