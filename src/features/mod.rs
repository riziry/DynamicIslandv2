//! The app's subsystems. Each one owns its own state (private fields) and the rules that change
//! it, and builds the JSON its QML page shows. None of them sees `AppController`: what one needs
//! from elsewhere (settings, the time, whether the island is open, the theme colors) comes in as
//! arguments, and what it wants done elsewhere (a toast, a re-publish) goes back as a return value.
//! That keeps each file readable and testable on its own; `crate::controller` wires them together.
//!
//! | file            | owns                                                                    |
//! |-----------------|-------------------------------------------------------------------------|
//! | toasts.rs       | the event on screen, the queue behind it, priorities, `ToastEvent`      |
//! | presence.rs     | fullscreen / overlap detection and the mini tab (peek, reveal)          |
//! | media.rs        | the playing song: snapshot, position, who holds the pill, art revision |
//! | lyrics.rs       | LRCLIB lookups, timing nudges, the line on the closed pill              |
//! | timer.rs        | countdowns and Focus sessions                                           |
//! | weather.rs      | Home's weather reading and when to fetch it                             |
//! | power.rs        | the battery reading and its low / critical / charging notes             |
//! | privacy_dots.rs | which apps use the camera / microphone                                  |
//! | notifications.rs| app notifications: muting, Do Not Disturb, listener status             |
//! | toggles.rs      | Caffeine and party mode                                                 |
//! | ai_chat.rs      | the AI page: service, streaming, models / usage caches, attachments    |
//! | launcher.rs     | the launcher: query, results, selection, the app index                  |
//! | wallpapers.rs   | the wallpaper picker: local folder, online lists, downloads            |
//! | clipboard.rs    | clipboard history and the "Copied" note                                 |
//! | shelf.rs        | the Shelf's file list (cached: thumbnails are slow)                     |
//! | windows.rs      | Settings / setup wizard / floating To-do windows                        |
//! | system.rs       | the System page's stats                                                 |
//! | pages.rs        | page order, hidden pages, Home shortcuts                                |
//! | todos.rs        | to-do list edits and the To-do slice                                    |
//! | theme.rs        | theme tokens, fonts and the Theme slice                                 |

pub mod ai_chat;
pub mod clipboard;
pub mod launcher;
pub mod lyrics;
pub mod media;
pub mod notifications;
pub mod pages;
pub mod power;
pub mod presence;
pub mod privacy_dots;
pub mod shelf;
pub mod system;
pub mod theme;
pub mod timer;
pub mod todos;
pub mod toasts;
pub mod toggles;
pub mod wallpapers;
pub mod weather;
pub mod windows;
