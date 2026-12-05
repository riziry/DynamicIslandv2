//! The island's pages: their order and visibility (settings), the pages the island has right now,
//! and Home's shortcut tiles.

use crate::store::AppSettings;

pub const ALL_PAGES: &[&str] = &["home", "media", "ai", "timer", "todo", "shelf", "system", "games"];

/// Home's shortcut tiles: (id, glyph, label).
pub const HOME_SHORTCUT_CATALOG: &[(&str, &str, &str)] = &[
    ("search", "search", "Search"),
    ("caffeine", "caffeine", "Caffeine"),
    ("walls", "walls", "Wallpapers"),
    ("timer", "timer", "Timer"),
    ("settings", "settings", "Settings"),
    ("ai", "ai", "AI"),
    ("todo", "todo", "To-do"),
    ("shelf", "shelf", "Shelf"),
    ("system", "system", "System"),
    ("games", "games", "Games"),
    ("media", "media", "Media"),
];

/// A page's label and glyph (the dock and the Settings list).
pub fn label_glyph(page: &str) -> (&'static str, &'static str) {
    match page {
        "home" => ("Home", "\u{E80F}"),
        "media" => ("Media", "\u{E8D6}"),
        "ai" => ("AI", "\u{E8BD}"),
        "timer" => ("Timer", "\u{E916}"),
        "todo" => ("To-do", "\u{E9D5}"),
        "shelf" => ("Shelf", "\u{E8B7}"),
        "system" => ("System", "\u{E9D9}"),
        "games" => ("Games", "\u{E7FC}"),
        _ => ("Home", "\u{E80F}"),
    }
}

/// What the island has right now, beyond the settings.
pub struct PageContext<'a> {
    /// a player is open (the Media page shows only then)
    pub media_session: bool,
    /// a hidden page opened for the moment (a toast or hotkey asked for it)
    pub transient: Option<&'a str>,
}

/// The pages in the user's order (unknown names dropped, missing ones appended). Without
/// `include_hidden`: only those the island shows now (hidden ones, Media without a player and a
/// popped-out To-do left out; Home and a transient page always in).
pub fn ordered(s: &AppSettings, ctx: &PageContext, include_hidden: bool) -> Vec<String> {
    let mut res: Vec<String> = Vec::new();
    for k in &s.page_order {
        if ALL_PAGES.contains(&k.as_str()) && !res.contains(k) {
            res.push(k.clone());
        }
    }
    for &k in ALL_PAGES {
        if !res.iter().any(|r| r == k) {
            res.push(k.to_string());
        }
    }
    if !include_hidden {
        res.retain(|k| {
            if k == "home" {
                return true;
            }
            // popped out into its own window: the island gets it back when that closes
            if k == "todo" && s.todo_float {
                return false;
            }
            if ctx.transient == Some(k.as_str()) {
                return true;
            }
            if k == "media" && !ctx.media_session {
                return false;
            }
            !s.hidden_pages.contains(k)
        });
    }
    res
}

/// Home's tiles (at most 5, in the user's order; the default five when none are picked).
pub fn home_shortcuts(s: &AppSettings) -> Vec<String> {
    if s.home_tiles.is_empty() {
        return ["search", "caffeine", "walls", "timer", "settings"].into_iter().map(String::from).collect();
    }
    let mut out: Vec<String> = Vec::new();
    for id in &s.home_tiles {
        if HOME_SHORTCUT_CATALOG.iter().any(|(k, _, _)| k == id) && !out.contains(id) {
            out.push(id.clone());
            if out.len() >= 5 {
                break;
            }
        }
    }
    if out.is_empty() {
        out.push("search".to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_keeps_the_users_order_and_hides_what_isnt_there() {
        let mut s = AppSettings::default();
        s.page_order = vec!["timer".into(), "bogus".into(), "home".into(), "timer".into()];
        s.hidden_pages = vec!["games".into()];
        s.todo_float = true;
        let ctx = PageContext { media_session: false, transient: None };
        let all = ordered(&s, &ctx, true);
        assert_eq!(&all[..3], &["timer", "home", "media"]);
        assert_eq!(all.len(), ALL_PAGES.len());
        let shown = ordered(&s, &ctx, false);
        assert!(!shown.iter().any(|p| p == "media" || p == "games" || p == "todo"));
        // a hidden page asked for right now shows
        let ctx = PageContext { media_session: false, transient: Some("games") };
        assert!(ordered(&s, &ctx, false).iter().any(|p| p == "games"));
    }
}
