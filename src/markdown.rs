// Full Markdown AST & Qt RichText HTML serializer for AI chat:
// Headings, fenced code blocks (with language label & Copy button), tables, blockquotes,
// nested unordered/ordered/task lists, horizontal rules, and rich inline spans & links.

use regex::Regex;
use serde_json::{json, Value};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

impl TextAlign {
    pub fn as_str(self) -> &'static str {
        match self {
            TextAlign::Left => "left",
            TextAlign::Center => "center",
            TextAlign::Right => "right",
        }
    }
}

#[derive(Clone, Debug)]
pub enum MdBlock {
    Paragraph(String),
    Heading {
        level: usize,
        raw: String,
    },
    Code {
        id: usize,
        lang: String,
        code: String,
    },
    Rule,
    Quote(Vec<MdBlock>),
    ListItem {
        marker: String,
        ordered: bool,
        task: Option<bool>,
        level: usize,
        raw: String,
        continuation: bool,
    },
    Table {
        headers: Vec<String>,
        aligns: Vec<TextAlign>,
        rows: Vec<Vec<String>>,
        col_weights: Vec<f32>,
    },
}

pub struct MdStyle<'a> {
    pub accent: &'a str,
    pub code_bg: &'a str,
    pub muted: &'a str,
    pub mono_font: &'a str,
}

pub fn markdown_to_json(md: &str, style: &MdStyle<'_>) -> Value {
    let norm = md.replace('\r', "").replace('\t', "    ");
    let lines: Vec<&str> = norm.split('\n').collect();
    let mut code_seq = 0usize;
    let blocks = parse_blocks(&lines, &mut code_seq);
    blocks_to_json(&blocks, style)
}

fn blocks_to_json(blocks: &[MdBlock], style: &MdStyle<'_>) -> Value {
    let mut arr = Vec::with_capacity(blocks.len());
    for blk in blocks {
        match blk {
            MdBlock::Paragraph(raw) => {
                arr.push(json!({
                    "kind": "p",
                    "html": inline_to_html(raw, style),
                }));
            }
            MdBlock::Heading { level, raw } => {
                arr.push(json!({
                    "kind": "h",
                    "level": *level,
                    "html": inline_to_html(raw, style),
                }));
            }
            MdBlock::Code { id, lang, code } => {
                arr.push(json!({
                    "kind": "code",
                    "id": *id,
                    "lang": if lang.is_empty() { "code".to_string() } else { lang.to_ascii_lowercase() },
                    "code": code,
                }));
            }
            MdBlock::Rule => {
                arr.push(json!({ "kind": "rule" }));
            }
            MdBlock::Quote(inner) => {
                arr.push(json!({
                    "kind": "quote",
                    "blocks": blocks_to_json(inner, style),
                }));
            }
            MdBlock::ListItem {
                marker,
                ordered,
                task,
                level,
                raw,
                continuation,
            } => {
                let bullet = if *ordered {
                    marker.clone()
                } else {
                    match level % 3 {
                        0 => "\u{2022}".to_string(),
                        1 => "\u{25E6}".to_string(),
                        _ => "\u{25AA}".to_string(),
                    }
                };
                let task_state = match task {
                    None => -1,
                    Some(false) => 0,
                    Some(true) => 1,
                };
                let mut html = inline_to_html(raw, style);
                if *task == Some(true) {
                    html = format!("<span style=\"color:{};\"><s>{}</s></span>", style.muted, html);
                }
                arr.push(json!({
                    "kind": "list",
                    "marker": bullet,
                    "ordered": *ordered,
                    "task": task_state,
                    "level": *level,
                    "continuation": *continuation,
                    "html": html,
                }));
            }
            MdBlock::Table {
                headers,
                aligns,
                rows,
                col_weights,
            } => {
                let h_json: Vec<String> = headers.iter().map(|h| inline_to_html(h, style)).collect();
                let a_json: Vec<&str> = aligns.iter().map(|a| a.as_str()).collect();
                let r_json: Vec<Vec<String>> = rows
                    .iter()
                    .map(|r| r.iter().map(|c| inline_to_html(c, style)).collect())
                    .collect();
                arr.push(json!({
                    "kind": "table",
                    "headers": h_json,
                    "aligns": a_json,
                    "rows": r_json,
                    "weights": col_weights,
                }));
            }
        }
    }
    Value::Array(arr)
}

fn is_fence(tr: &str) -> bool {
    tr.starts_with("```") || tr.starts_with("~~~")
}

fn is_table_sep(line: &str) -> bool {
    static SEP_RE: OnceLock<Regex> = OnceLock::new();
    if !line.contains('-') || (!line.contains('|') && !line.trim().starts_with(':')) {
        return false;
    }
    let re = SEP_RE
        .get_or_init(|| Regex::new(r"^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$").unwrap());
    re.is_match(line)
}

fn parse_blocks(lines: &[&str], code_seq: &mut usize) -> Vec<MdBlock> {
    static HEAD_RE: OnceLock<Regex> = OnceLock::new();
    static RULE_RE: OnceLock<Regex> = OnceLock::new();
    static LIST_RE: OnceLock<Regex> = OnceLock::new();
    static TASK_RE: OnceLock<Regex> = OnceLock::new();

    let head_re = HEAD_RE.get_or_init(|| Regex::new(r"^(#{1,6})\s+(.*?)\s*#*$").unwrap());
    let rule_re = RULE_RE.get_or_init(|| Regex::new(r"^(\-{3,}|\*{3,}|_{3,})$").unwrap());
    let list_re =
        LIST_RE.get_or_init(|| Regex::new(r"^(\s*)([-*+•]|\d{1,3}[.)])\s+(.*)$").unwrap());
    let task_re = TASK_RE.get_or_init(|| Regex::new(r"(?s)^\[([ xX])\]\s+(.*)$").unwrap());

    let mut out: Vec<MdBlock> = Vec::new();
    let mut para: Vec<&str> = Vec::new();
    let mut in_list = false;

    let flush_para = |para: &mut Vec<&str>, out: &mut Vec<MdBlock>| {
        if !para.is_empty() {
            let joined = para.join("\n");
            para.clear();
            out.push(MdBlock::Paragraph(joined));
        }
    };

    let mut i = 0usize;
    while i < lines.len() {
        let l = lines[i];
        let tr = l.trim();
        let was_list = in_list;
        in_list = false;

        if is_fence(tr) {
            flush_para(&mut para, &mut out);
            let fence = &tr[..3];
            let lang = tr[3..].trim().to_string();
            let mut code_lines = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim().starts_with(fence) {
                code_lines.push(lines[i]);
                i += 1;
            }
            let cid = *code_seq;
            *code_seq += 1;
            out.push(MdBlock::Code {
                id: cid,
                lang,
                code: code_lines.join("\n"),
            });
            i += 1;
            continue;
        }

        if tr.is_empty() {
            flush_para(&mut para, &mut out);
            i += 1;
            continue;
        }

        if let Some(cap) = head_re.captures(tr) {
            flush_para(&mut para, &mut out);
            out.push(MdBlock::Heading {
                level: cap[1].len(),
                raw: cap[2].to_string(),
            });
            i += 1;
            continue;
        }

        let compact_rule: String = tr.chars().filter(|c| !c.is_whitespace()).collect();
        if rule_re.is_match(&compact_rule) {
            flush_para(&mut para, &mut out);
            out.push(MdBlock::Rule);
            i += 1;
            continue;
        }

        if tr.starts_with('>') {
            flush_para(&mut para, &mut out);
            let mut q_lines: Vec<String> = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('>') {
                let qt = lines[i].trim().trim_start_matches('>');
                let qt = qt.strip_prefix(' ').unwrap_or(qt);
                q_lines.push(qt.to_string());
                i += 1;
            }
            let q_refs: Vec<&str> = q_lines.iter().map(|s| s.as_str()).collect();
            out.push(MdBlock::Quote(parse_blocks(&q_refs, code_seq)));
            continue;
        }

        if l.contains('|') && i + 1 < lines.len() && is_table_sep(lines[i + 1]) {
            flush_para(&mut para, &mut out);
            let raw_head = split_table_cells(l);
            let aligns = parse_table_aligns(lines[i + 1], raw_head.len());
            let mut raw_rows = Vec::new();
            i += 2;
            while i < lines.len() && lines[i].contains('|') && !lines[i].trim().is_empty() {
                raw_rows.push(split_table_cells(lines[i]));
                i += 1;
            }
            let cols = raw_head.len().max(1);
            let mut weights = vec![4.0f32; cols];
            for c in 0..cols {
                let mut mx = raw_head.get(c).map(|s| s.chars().count()).unwrap_or(4);
                for r in &raw_rows {
                    if let Some(cell) = r.get(c) {
                        mx = mx.max(cell.chars().count());
                    }
                }
                weights[c] = (mx as f32).clamp(4.0, 36.0);
            }
            let rows = raw_rows
                .into_iter()
                .map(|r| {
                    (0..cols)
                        .map(|c| r.get(c).cloned().unwrap_or_default())
                        .collect()
                })
                .collect();
            out.push(MdBlock::Table {
                headers: raw_head,
                aligns,
                rows,
                col_weights: weights,
            });
            continue;
        }

        if let Some(cap) = list_re.captures(l) {
            flush_para(&mut para, &mut out);
            let indent = cap[1].len();
            let marker = cap[2].to_string();
            let mut text = cap[3].to_string();
            while i + 1 < lines.len() {
                let nx = lines[i + 1];
                let nx_tr = nx.trim();
                if nx_tr.is_empty()
                    || list_re.is_match(nx)
                    || is_fence(nx_tr)
                    || nx_tr.starts_with('#')
                    || nx_tr.starts_with('>')
                    || nx_tr.starts_with('|')
                {
                    break;
                }
                let nx_ind = nx.len() - nx.trim_start().len();
                if nx_ind <= indent && !was_list {
                    break;
                }
                text.push('\n');
                text.push_str(nx_tr);
                i += 1;
            }
            let ordered = marker
                .chars()
                .next()
                .map(|c| c.is_ascii_digit())
                .unwrap_or(false);
            let mut task = None;
            if let Some(tc) = task_re.captures(&text) {
                task = Some(&tc[1] != " ");
                text = tc[2].to_string();
            }
            out.push(MdBlock::ListItem {
                marker,
                ordered,
                task,
                level: (indent / 2).min(4),
                raw: text,
                continuation: was_list,
            });
            in_list = true;
            i += 1;
            continue;
        }

        para.push(tr);
        i += 1;
    }

    flush_para(&mut para, &mut out);
    out
}

fn split_table_cells(line: &str) -> Vec<String> {
    let mut t = line.trim();
    if let Some(s) = t.strip_prefix('|') {
        t = s;
    }
    if t.ends_with('|') && !t.ends_with("\\|") {
        t = &t[..t.len() - 1];
    }
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'|') {
            cur.push('|');
            chars.next();
        } else if c == '|' {
            cells.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    cells.push(cur.trim().to_string());
    cells
}

fn parse_table_aligns(sep: &str, count: usize) -> Vec<TextAlign> {
    let cells = split_table_cells(sep);
    (0..count)
        .map(|i| {
            let s = cells.get(i).map(|x| x.as_str()).unwrap_or("");
            if s.starts_with(':') && s.ends_with(':') {
                TextAlign::Center
            } else if s.ends_with(':') {
                TextAlign::Right
            } else {
                TextAlign::Left
            }
        })
        .collect()
}

fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

pub fn inline_to_html(input: &str, style: &MdStyle<'_>) -> String {
    let lines: Vec<&str> = input.split('\n').collect();
    let mut out = String::new();
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            out.push_str("<br/>");
        }
        let cleaned = line.trim_end_matches('\\').trim_end();
        render_inline_segment(cleaned, style, &mut out);
    }
    out
}

fn render_inline_segment(s: &str, style: &MdStyle<'_>, out: &mut String) {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut lit_start = 0usize;

    let flush_lit = |from: usize, to: usize, out: &mut String| {
        if to > from {
            out.push_str(&escape_html(&s[from..to]));
        }
    };

    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            let next_c = s[i + 1..].chars().next().unwrap();
            if "\\`*_{}[]()#+-.!|~>".contains(next_c) {
                flush_lit(lit_start, i, out);
                out.push_str(&escape_html(&next_c.to_string()));
                i += 1 + next_c.len_utf8();
                lit_start = i;
                continue;
            }
        }

        // Inline `code`
        if bytes[i] == b'`' {
            let mut ticks = 0usize;
            while i + ticks < bytes.len() && bytes[i + ticks] == b'`' {
                ticks += 1;
            }
            let pat = &s[i..i + ticks];
            if let Some(rel_end) = s[i + ticks..].find(pat) {
                if rel_end > 0 {
                    flush_lit(lit_start, i, out);
                    let code_inner = escape_html(s[i + ticks..i + ticks + rel_end].trim());
                    out.push_str(&format!(
                        "<span style=\"font-family:'{}'; font-size:12px; background-color:{};\">&nbsp;{}&nbsp;</span>",
                        escape_html(style.mono_font),
                        style.code_bg,
                        code_inner
                    ));
                    i = i + ticks + rel_end + ticks;
                    lit_start = i;
                    continue;
                }
            }
        }

        // Bold **...** or __...__
        if i + 3 < bytes.len()
            && ((bytes[i] == b'*' && bytes[i + 1] == b'*')
                || (bytes[i] == b'_' && bytes[i + 1] == b'_'))
        {
            let delim = &s[i..i + 2];
            if let Some(rel_end) = s[i + 2..].find(delim) {
                if rel_end > 0 {
                    flush_lit(lit_start, i, out);
                    out.push_str("<b>");
                    render_inline_segment(&s[i + 2..i + 2 + rel_end], style, out);
                    out.push_str("</b>");
                    i = i + 2 + rel_end + 2;
                    lit_start = i;
                    continue;
                }
            }
        }

        // Strikethrough ~~...~~
        if i + 3 < bytes.len() && bytes[i] == b'~' && bytes[i + 1] == b'~' {
            if let Some(rel_end) = s[i + 2..].find("~~") {
                if rel_end > 0 {
                    flush_lit(lit_start, i, out);
                    out.push_str(&format!("<span style=\"color:{};\"><s>", style.muted));
                    render_inline_segment(&s[i + 2..i + 2 + rel_end], style, out);
                    out.push_str("</s></span>");
                    i = i + 2 + rel_end + 2;
                    lit_start = i;
                    continue;
                }
            }
        }

        // Link [label](url)
        if bytes[i] == b'[' {
            if let Some(close_br) = s[i + 1..].find("](") {
                let url_start = i + 1 + close_br + 2;
                if let Some(close_par) = s[url_start..].find(')') {
                    let label = &s[i + 1..i + 1 + close_br];
                    let raw_url = s[url_start..url_start + close_par]
                        .split_whitespace()
                        .next()
                        .unwrap_or("");
                    if !label.is_empty() && !raw_url.is_empty() {
                        flush_lit(lit_start, i, out);
                        out.push_str(&format!(
                            "<a href=\"{}\" style=\"color:{}; text-decoration:underline;\">",
                            escape_html(raw_url),
                            style.accent
                        ));
                        render_inline_segment(label, style, out);
                        out.push_str("</a>");
                        i = url_start + close_par + 1;
                        lit_start = i;
                        continue;
                    }
                }
            }
        }

        // Bare URL
        if s[i..].starts_with("https://") || s[i..].starts_with("http://") {
            let mut end = i;
            while end < bytes.len()
                && !bytes[end].is_ascii_whitespace()
                && !matches!(bytes[end], b'<' | b'>' | b'(' | b')' | b'[' | b']')
            {
                end += 1;
            }
            while end > i
                && matches!(
                    bytes[end - 1],
                    b'.' | b',' | b';' | b':' | b'!' | b'?' | b'\'' | b'"' | b'*' | b'_'
                )
            {
                end -= 1;
            }
            if end > i + 8 {
                flush_lit(lit_start, i, out);
                let url = escape_html(&s[i..end]);
                out.push_str(&format!(
                    "<a href=\"{}\" style=\"color:{}; text-decoration:underline;\">{}</a>",
                    url, style.accent, url
                ));
                i = end;
                lit_start = i;
                continue;
            }
        }

        // Italic *...*
        if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] != b' ' {
            if let Some(rel_end) = s[i + 1..].find('*') {
                if rel_end > 0 && s.as_bytes()[i + rel_end] != b' ' {
                    flush_lit(lit_start, i, out);
                    out.push_str("<i>");
                    render_inline_segment(&s[i + 1..i + 1 + rel_end], style, out);
                    out.push_str("</i>");
                    i = i + 1 + rel_end + 1;
                    lit_start = i;
                    continue;
                }
            }
        }

        let ch_len = s[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        i += ch_len;
    }

    flush_lit(lit_start, s.len(), out);
}
