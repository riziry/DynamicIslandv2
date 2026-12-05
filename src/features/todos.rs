//! The to-do list: edits (open items stay above done ones), the To-do slice and Home's card. The
//! list itself lives in the store (todos.json); these functions work on it.

use crate::store::{AppSettings, TodoItem};
use crate::theme::ThemeTokens;
use serde_json::{json, Value};
use std::collections::HashSet;

/// Adds an item above the done ones. False when it's empty or the list is full.
pub fn add(list: &mut Vec<TodoItem>, text: &str, max: i32) -> bool {
    let txt = text.trim();
    if txt.is_empty() || list.len() >= max.max(1) as usize {
        return false;
    }
    let first_done = list.iter().position(|t| t.done).unwrap_or(list.len());
    list.insert(first_done, TodoItem::new(txt.to_string()));
    true
}

/// Ticks an item on or off (open items above done ones, each group in its order).
pub fn toggle(list: &mut [TodoItem], idx: usize) -> bool {
    let Some(it) = list.get_mut(idx) else { return false };
    it.done = !it.done;
    list.sort_by_key(|t| t.done);
    true
}

/// New text for an item; empty text deletes it.
pub fn edit(list: &mut Vec<TodoItem>, idx: usize, text: &str) -> bool {
    if idx >= list.len() {
        return false;
    }
    let txt = text.trim();
    if txt.is_empty() {
        list.remove(idx);
    } else {
        list[idx].text = txt.to_string();
    }
    true
}

pub fn delete(list: &mut Vec<TodoItem>, idx: usize) -> bool {
    if idx >= list.len() {
        return false;
    }
    list.remove(idx);
    true
}

pub fn clear_done(list: &mut Vec<TodoItem>) {
    list.retain(|t| !t.done);
}

pub fn open_count(list: &[TodoItem]) -> usize {
    list.iter().filter(|t| !t.done).count()
}

/// The To-do slice.
pub fn slice(list: &[TodoItem], s: &AppSettings) -> Value {
    let total = list.len();
    let done = list.iter().filter(|t| t.done).count();
    let count_lbl = if total == 0 {
        String::new()
    } else if done == total {
        format!("All {} done", total)
    } else {
        format!("{} of {} done", done, total)
    };
    let prog = if total > 0 { done as f64 / total as f64 } else { 0.0 };
    // `key` is stable across edits / reorders so QML can diff rows (and animate them) instead of
    // rebuilding the whole list on every change.
    let mut seen_keys = HashSet::new();
    let rows: Vec<Value> = list
        .iter()
        .enumerate()
        .map(|(idx, it)| {
            let mut key = format!("t{}", it.created);
            let mut n = 1;
            while !seen_keys.insert(key.clone()) {
                n += 1;
                key = format!("t{}-{}", it.created, n);
            }
            json!({ "key": key, "idx": idx, "text": it.text, "done": it.done, "age": it.age_label() })
        })
        .collect();
    json!({
        "items": rows,
        "total": total,
        "done": done,
        "max": s.todo_max,
        "countLabel": count_lbl,
        "progress": prog,
    })
}

/// Home's "Now" card when neither a timer nor a song has it: the first open to-do.
pub fn now_card(list: &[TodoItem], t: &ThemeTokens) -> Value {
    let open: Vec<&TodoItem> = list.iter().filter(|t| !t.done).collect();
    let n = open.len();
    let (title, sub) = if let Some(first) = open.first() {
        (
            first.text.clone(),
            if n > 1 {
                format!("{} more to-do{}", n - 1, if n == 2 { "" } else { "s" })
            } else {
                "Last one on the list".to_string()
            },
        )
    } else {
        ("You're all caught up".to_string(), "No to-dos · click to add one".to_string())
    };
    json!({
        "kind": "todo",
        "page": "todo",
        "glyph": "\u{E73E}",
        "title": title,
        "sub": sub,
        "progress": 0.0,
        "showProgress": false,
        "artUrl": "",
        "barColor": t.accent.to_qml(),
        "quickAction": "",
        "quickGlyph": "chevron-right",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_items_stay_above_done_ones() {
        let mut l = Vec::new();
        assert!(add(&mut l, "a", 10));
        assert!(add(&mut l, "b", 10));
        assert!(!add(&mut l, "  ", 10));
        toggle(&mut l, 0); // "a" done → goes below "b"
        assert_eq!(l.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        assert!(add(&mut l, "c", 10)); // above the done one
        assert_eq!(l.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["b", "c", "a"]);
        assert!(!add(&mut l, "d", 3)); // full
        clear_done(&mut l);
        assert_eq!(open_count(&l), 2);
    }
}
