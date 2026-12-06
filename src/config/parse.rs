//! Reads the config file's syntax (Hyprland-style) into a flat list of `section:key = value`.
//!
//! ```text
//! # a comment (a `#` that starts the line, or follows a space and is followed by one)
//! $accent = #7aa2f7               # a variable, used later as $accent
//! source = ~/themes/night.conf    # read another file here (relative to this one)
//!
//! island {                        # a section …
//!     scale = 1.2
//! }
//! island:offset_y = 4             # … or the same thing on one line
//! appearance {
//!     custom_accent = $accent
//! }
//! ```
//!
//! Values are the rest of the line, trimmed. Wrap one in double quotes to keep spaces at its ends
//! or a ` # ` inside it (`\"` and `\\` inside quotes). Later lines win over earlier ones.
//!
//! A text over several lines goes between `"""` lines, kept exactly (no comments, no variables):
//!
//! ```text
//! ai {
//!     system_prompt = """
//! # Be brief
//! Answer in the user's language.
//! """
//! }
//! ```

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// One `key = value` line, with where it came from (so the app can write a new value back there).
#[derive(Clone, Debug)]
pub struct Entry {
    /// `section:key`, lower case.
    pub path: String,
    pub value: String,
    pub file: PathBuf,
    /// 0-based line index in `file`.
    pub line: usize,
    /// Its last line (after `line` only for a `"""` text).
    pub end_line: usize,
}

#[derive(Clone, Debug)]
pub struct Problem {
    pub file: PathBuf,
    pub line: usize,
    pub msg: String,
}

impl Problem {
    pub fn describe(&self, main: &Path) -> String {
        let name = if self.file == main {
            String::new()
        } else {
            format!(
                "{} ",
                self.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            )
        };
        format!("{}line {}: {}", name, self.line + 1, self.msg)
    }
}

#[derive(Default, Debug)]
pub struct Parsed {
    pub entries: Vec<Entry>,
    pub problems: Vec<Problem>,
    /// Every file read (the main file first), for the watcher.
    pub files: Vec<PathBuf>,
}

pub fn parse_file(path: &Path) -> Parsed {
    let mut out = Parsed::default();
    let mut vars = HashMap::new();
    read_into(path, &mut vars, &mut out, 0);
    out
}

fn read_into(path: &Path, vars: &mut HashMap<String, String>, out: &mut Parsed, depth: usize) {
    // Windows paths: the same file whatever the case of its letters
    let key = path.to_string_lossy().to_lowercase();
    if out.files.iter().any(|f| f.to_string_lossy().to_lowercase() == key) {
        return; // sourced twice / in a loop: once is enough
    }
    out.files.push(path.to_path_buf());
    let Ok(raw) = fs::read_to_string(path) else {
        return;
    };
    let text = raw.trim_start_matches('\u{feff}');
    parse_text(text, path, vars, out, depth);
}

fn parse_text(
    text: &str,
    path: &Path,
    vars: &mut HashMap<String, String>,
    out: &mut Parsed,
    depth: usize,
) {
    let mut sections: Vec<(String, usize)> = Vec::new();
    let problem = |out: &mut Parsed, line: usize, msg: String| {
        out.problems.push(Problem { file: path.to_path_buf(), line, msg })
    };

    let all: Vec<&str> = text.lines().collect();
    let mut next = 0;
    while next < all.len() {
        let i = next;
        next += 1;
        let raw_line = all[i];
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line == "}" {
            if sections.pop().is_none() {
                problem(out, i, "a `}` with no section to close".into());
            }
            continue;
        }
        if let Some(name) = line.strip_suffix('{') {
            let name = name.trim();
            if name.is_empty() || name.contains('=') || name.contains(' ') {
                problem(out, i, format!("`{}` isn't a section name", name));
            }
            sections.push((name.to_ascii_lowercase(), i));
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            problem(out, i, format!("expected `key = value`, found `{}`", line));
            continue;
        };
        let key = k.trim();
        let mut v = v.trim().to_string();
        // `key = """` … `"""`: the lines in between, as they are (# and } included)
        if v == "\"\"\"" {
            let mut body: Vec<&str> = Vec::new();
            let mut closed = false;
            while next < all.len() {
                let l = all[next];
                next += 1;
                if l.trim() == "\"\"\"" {
                    closed = true;
                    break;
                }
                body.push(l);
            }
            if !closed {
                problem(out, i, "a `\"\"\"` text is never closed with `\"\"\"`".into());
            }
            v = format!("\"\"\"{}", body.join("\n"));
        }
        let end_line = next - 1;
        let value = match v.strip_prefix("\"\"\"") {
            Some(body) => body.to_string(), // no $variables inside long texts either
            None => expand_vars(&unquote(&v), vars),
        };

        if let Some(var) = key.strip_prefix('$') {
            vars.insert(var.to_string(), value);
            continue;
        }
        if key.eq_ignore_ascii_case("source") && sections.is_empty() {
            if depth > 8 {
                problem(out, i, "sources nested too deeply".into());
                continue;
            }
            let target = resolve_path(&value, path);
            if !target.exists() {
                problem(out, i, format!("can't find `{}`", target.display()));
                continue;
            }
            read_into(&target, vars, out, depth + 1);
            continue;
        }

        let mut full: Vec<&str> = sections.iter().map(|(s, _)| s.as_str()).collect();
        let lower = key.to_ascii_lowercase();
        full.extend(lower.split(':'));
        if full.len() != 2 {
            problem(
                out,
                i,
                format!("`{}` needs a section (e.g. `island {{ … }}` or `island:{}`)", key, key),
            );
            continue;
        }
        out.entries.push(Entry {
            path: full.join(":"),
            value,
            file: path.to_path_buf(),
            line: i,
            end_line,
        });
    }
    for (name, line) in sections {
        problem(out, line, format!("section `{}` is never closed with `}}`", name));
    }
}

/// The part of a line before its comment. A `#` starts a comment at the start of the line or after
/// a space when a space or the line's end follows it, so colors like `#7aa2f7` are values.
/// Nothing inside double quotes is a comment.
pub fn strip_comment(line: &str) -> &str {
    let b = line.as_bytes();
    let mut in_q = false;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' if in_q => i += 1,
            b'"' => in_q = !in_q,
            b'#' if !in_q => {
                let before_ok = i == 0 || b[i - 1] == b' ' || b[i - 1] == b'\t';
                let after = b.get(i + 1).copied();
                let only_ws_before = line[..i].trim().is_empty();
                if only_ws_before || (before_ok && matches!(after, None | Some(b' ') | Some(b'\t') | Some(b'#'))) {
                    return &line[..i];
                }
            }
            _ => {}
        }
        i += 1;
    }
    line
}

/// Where the value starts and ends on a raw line (for rewriting it in place), or None.
pub fn value_span(line: &str) -> Option<(usize, usize)> {
    let code = strip_comment(line);
    let eq = code.find('=')?;
    let after = &code[eq + 1..];
    let lead = after.len() - after.trim_start().len();
    let start = eq + 1 + lead;
    let end = eq + 1 + after.trim_end().len();
    Some((start, end.max(start)))
}

/// A value without its quotes, when it's one quoted string (`"C:\a b.exe" "D:\c d.txt"` is two and
/// stays as written). `\"`, `\\` and `\n` are escapes; any other backslash is kept, so Windows
/// paths read as typed.
pub fn unquote(v: &str) -> String {
    if !(v.len() >= 2 && v.starts_with('"') && v.ends_with('"')) {
        return v.to_string();
    }
    let inner = &v[1..v.len() - 1];
    let mut s = String::with_capacity(inner.len());
    let mut it = inner.chars();
    while let Some(c) = it.next() {
        match c {
            '\\' => match it.next() {
                Some('n') => s.push('\n'),
                Some(o @ ('"' | '\\')) => s.push(o),
                Some(o) => {
                    s.push('\\');
                    s.push(o);
                }
                None => s.push('\\'),
            },
            // a quote of its own inside: not one string
            '"' => return v.to_string(),
            o => s.push(o),
        }
    }
    s
}

/// A value as it should be written: quoted when it would not read back the same otherwise.
pub fn quote_if_needed(v: &str) -> String {
    // several lines: a """ block, unless a line of it is """ itself (then the escaped form below)
    if v.contains('\n') && !v.ends_with('\n') && !v.lines().any(|l| l.trim() == "\"\"\"") {
        return format!("\"\"\"\n{}\n\"\"\"", v);
    }
    let needs = v != v.trim()
        || v.starts_with('"')
        || v.contains(" #")
        || v.contains('\t')
        || v.contains('\n')
        || v.starts_with('$')
        || v.starts_with('#') && !looks_like_color(v);
    if !needs {
        return v.to_string();
    }
    let mut s = String::from("\"");
    for c in v.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            o => s.push(o),
        }
    }
    s.push('"');
    s
}

fn looks_like_color(v: &str) -> bool {
    let h = &v[1..];
    matches!(h.len(), 3 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit())
}

fn expand_vars(v: &str, vars: &HashMap<String, String>) -> String {
    if !v.contains('$') {
        return v.to_string();
    }
    let mut out = String::new();
    let mut rest = v;
    while let Some(pos) = rest.find('$') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 1..];
        let len = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        let name = &after[..len];
        match vars.get(name) {
            Some(val) if !name.is_empty() => out.push_str(val),
            _ => {
                out.push('$');
                out.push_str(name);
            }
        }
        rest = &after[len..];
    }
    out.push_str(rest);
    out
}

fn resolve_path(v: &str, from: &Path) -> PathBuf {
    let v = v.trim().replace('/', "\\"); // Windows separators, also in messages
    let p = if let Some(rest) = v.strip_prefix("~\\") {
        std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join(rest)
    } else {
        PathBuf::from(&v)
    };
    let full = if p.is_absolute() {
        p
    } else {
        from.parent().map(|d| d.join(&p)).unwrap_or(p)
    };
    normalize(&full)
}

/// `a\b\..\c` → `a\c`, without touching the disk (so a loop through `..` is seen as one).
fn normalize(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Parsed {
        let mut out = Parsed::default();
        parse_text(text, Path::new("test.conf"), &mut HashMap::new(), &mut out, 0);
        out
    }

    #[test]
    fn sections_flat_keys_vars_and_comments() {
        let p = parse(
            "# header\n$acc = #7aa2f7   # a color, not a comment\nappearance {\n  custom_accent = $acc\n  palette = custom # trailing\n}\nisland:scale = 1.25\n",
        );
        assert!(p.problems.is_empty(), "{:?}", p.problems);
        let got: Vec<(String, String)> =
            p.entries.iter().map(|e| (e.path.clone(), e.value.clone())).collect();
        assert_eq!(
            got,
            vec![
                ("appearance:custom_accent".into(), "#7aa2f7".into()),
                ("appearance:palette".into(), "custom".into()),
                ("island:scale".into(), "1.25".into()),
            ]
        );
        assert_eq!(p.entries[0].line, 3);
    }

    #[test]
    fn quotes_keep_spaces_and_hashes() {
        let p = parse("ai {\n system_prompt = \"Be brief # really \\\"brief\\\" \"\n}\n");
        assert_eq!(p.entries[0].value, "Be brief # really \"brief\" ");
        assert_eq!(unquote(&quote_if_needed("Be brief # really \"brief\" ")), "Be brief # really \"brief\" ");
        // Windows paths keep their backslashes; two quoted parts stay as written
        assert_eq!(unquote(r#""C:\Program Files\App\app.exe""#), r"C:\Program Files\App\app.exe");
        assert_eq!(unquote(r#""C:\a b.exe" "D:\c d.txt""#), r#""C:\a b.exe" "D:\c d.txt""#);
        assert_eq!(unquote(&quote_if_needed(r"C:\x\ y")), r"C:\x\ y");
    }

    #[test]
    fn problems_are_reported_with_lines() {
        let p = parse("island {\n scale 2\n}\n}\nnosection = 1\nclock {\n");
        let lines: Vec<usize> = p.problems.iter().map(|x| x.line).collect();
        assert_eq!(lines, vec![1, 3, 4, 5]);
    }

    #[test]
    fn sourced_files_share_variables_and_loops_stop() {
        let dir = std::env::temp_dir().join(format!("di-source-test-{}", std::process::id()));
        let _ = fs::create_dir_all(dir.join("themes"));
        let main = dir.join("main.conf");
        fs::write(&main, "$acc = #112233\nsource = themes/night.conf\nclock:seconds = true\n").unwrap();
        // night.conf uses the variable and sources main.conf back: read once, no loop
        fs::write(dir.join("themes").join("night.conf"), "theme:accent = $acc\nsource = ../main.conf\n").unwrap();
        let p = parse_file(&main);
        assert!(p.problems.is_empty(), "{:?}", p.problems);
        let got: Vec<(&str, &str)> = p.entries.iter().map(|e| (e.path.as_str(), e.value.as_str())).collect();
        assert_eq!(got, vec![("theme:accent", "#112233"), ("clock:seconds", "true")]);
        assert_eq!(p.files.len(), 2);
        assert!(p.entries[0].file.ends_with("night.conf"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn value_span_skips_comment() {
        let l = "    scale = 1.2   # bigger";
        let (s, e) = value_span(l).unwrap();
        assert_eq!(&l[s..e], "1.2");
    }
}
