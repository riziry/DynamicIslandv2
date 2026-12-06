//! The app's coordinator. The subsystems in `crate::features` each own their state and rules;
//! `AppController` holds one of each, routes Qt actions and service events to them, carries out
//! what they hand back (toasts, re-publishing), and composes the views that span several of them
//! (the island, Settings).
//!
//! Its own state is small: the island's navigation (`Shell`: open or closed, which page, which
//! overlay), the OS service handles (`Services`) and the periodic schedule (`Schedule`).
//!
//! | file            | what's in it                                                          |
//! |-----------------|-----------------------------------------------------------------------|
//! | mod.rs          | the `AppController` struct, `new()`, queries that span subsystems     |
//! | services.rs     | `Services`: audio, brightness, media, hotkeys, updater … handles       |
//! | shell.rs        | `Shell`: expand / collapse, overlays, window topology                 |
//! | tick.rs         | Qt hooks (`on_ready`, the adaptive `on_tick`, `on_action`), `Schedule` |
//! | publish.rs      | one `push_*` per slice (each asks its subsystem), the Settings slice  |
//! | island_view.rs  | the Island slice: the closed pill and the open island, from them all  |
//! | toast.rs        | posting / dismissing toasts, OSDs, battery notes, the welcome         |
//! | media.rs        | the song ↔ lyrics glue (lookups, the pill's line, nudges)             |
//! | timer.rs        | countdown glue (start, pause, Focus phases, time's up)                |
//! | config_sync.rs  | the config file (fluxisland.conf): load, hot reload, problems      |
//! | events/         | background `AppEvent`s from the services, one file per domain         |
//! | actions/        | QML actions (`Backend.dispatch`) and `--ipc`, one file per page       |
//! | util.rs         | sounds and the boot id                                                 |

pub mod actions;
mod config_sync;
mod events;
mod island_view;
mod media;
mod publish;
#[cfg(test)]
mod scenario;
mod services;
mod shell;
#[cfg(test)]
mod sim_dump;
mod tick;
mod timer;
mod toast;
mod util;

pub(crate) use util::*;

use crate::features::ai_chat::AiChat;
use crate::features::clipboard::Clipboard;
use crate::features::launcher::Launcher;
use crate::features::lyrics::LyricsState;
use crate::features::media::MediaState;
use crate::features::notifications::Notifications;
use crate::features::pages::{self, PageContext};
use crate::features::power::PowerState;
use crate::features::presence::Presence;
use crate::features::privacy_dots::PrivacyDots;
use crate::features::shelf::Shelf;
use crate::features::system::SystemPage;
use crate::features::timer::Timer;
use crate::features::toasts::Toasts;
use crate::features::toggles::Toggles;
use crate::features::wallpapers::Wallpapers;
use crate::features::weather::WeatherState;
use crate::features::windows::AuxWindows;
use crate::games::GamesState;
use crate::launcher::{current_wallpaper_path, current_wallpaper_seed};
use crate::qt;
use crate::services::power_sys::query_battery;
use crate::services::{AppEvent, EventSink};
use crate::store::Store;
use crate::theme::ThemeTokens;
use services::Services;
use shell::Shell;
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;
use tick::Schedule;

pub struct AppController {
    store: Store,
    sink: EventSink,
    rx: Receiver<AppEvent>,
    /// started by Windows (no "<name> is on" note)
    silent_start: bool,

    svc: Services,
    shell: Shell,
    sched: Schedule,

    presence: Presence,
    toasts: Toasts,
    media: MediaState,
    lyrics: LyricsState,
    timer: Timer,
    weather: WeatherState,
    power: PowerState,
    privacy: PrivacyDots,
    notes: Notifications,
    toggles: Toggles,
    ai: AiChat,
    launcher: Launcher,
    walls: Wallpapers,
    clip: Clipboard,
    shelf: Shelf,
    windows: AuxWindows,
    system: SystemPage,
    games: GamesState,
    /// the "config file has a mistake" note is up (a clean reload takes it away)
    config_problem_shown: bool,
}

impl AppController {
    pub fn new(store: Store, silent_start: bool) -> Self {
        let (tx, rx) = mpsc::channel::<AppEvent>();
        let now = Instant::now();
        let timer = Timer::new(store.s.timer_last_minutes);
        Self {
            sink: EventSink::new(tx),
            rx,
            silent_start,
            svc: Services::new(),
            shell: Shell::new(),
            sched: Schedule::new(now),
            presence: Presence::new(),
            toasts: Toasts::new(),
            media: MediaState::new(now),
            lyrics: LyricsState::new(now),
            timer,
            weather: WeatherState::new(now),
            power: PowerState::new(query_battery()),
            privacy: PrivacyDots::new(),
            notes: Notifications::new(),
            toggles: Toggles::new(),
            ai: AiChat::new(now),
            launcher: Launcher::new(now),
            walls: Wallpapers::new(current_wallpaper_seed(), current_wallpaper_path()),
            clip: Clipboard::new(now),
            shelf: Shelf::new(),
            windows: AuxWindows::new(),
            system: SystemPage::new(),
            games: GamesState::new(),
            config_problem_shown: false,
            store,
        }
    }

    pub fn tokens(&self) -> ThemeTokens {
        crate::features::theme::tokens(&self.store.s, self.walls.seed())
    }

    /// The theme's accent as QML takes it (most toasts use it).
    fn accent(&self) -> String {
        self.tokens().accent.to_qml()
    }

    /// The pages the island has right now (`include_hidden`: every page, in the user's order).
    pub fn ordered_pages(&self, include_hidden: bool) -> Vec<String> {
        let ctx = PageContext {
            media_session: self.media.has_session(),
            transient: self.shell.transient_page.as_deref(),
        };
        pages::ordered(&self.store.s, &ctx, include_hidden)
    }

    /// The island would be the mini tab now (see `Presence::want_tab`).
    fn want_mini(&self) -> bool {
        self.presence
            .want_tab(self.shell.is_open(), self.toasts.active_priority(), &self.store.s)
    }

    /// The island is the mini tab right now (wanted, and not revealed by the pointer).
    fn in_tab(&self) -> bool {
        self.want_mini() && !self.presence.revealed()
    }

    /// The pointer is on the island and Settings says toasts wait for it.
    fn hover_paused(&self) -> bool {
        self.shell.hovered && self.store.s.pause_on_hover
    }

    /// Synced lyrics ride on the closed pill: on in Settings, synced lyrics for this song, and
    /// music has the pill.
    fn lyrics_on_pill(&self, now: Instant) -> bool {
        self.lyrics.may_ride_pill(&self.store.s) && self.music_has_pill(now)
    }

    /// Music holds the closed pill: it plays (or just paused), and no running timer takes the pill
    /// from it. A timer running under music waits in its bubble, unless the timer bubble is off:
    /// then the countdown has the pill.
    fn music_has_pill(&self, now: Instant) -> bool {
        self.media.on_pill(now) && !(self.timer.running() && !self.store.s.timer_bubble)
    }

    /// Writes settings.json in a moment (several changes in a row are one write).
    fn save_soon(&mut self, ms: u64) {
        self.sched.save_due = Some(Instant::now() + std::time::Duration::from_millis(ms));
    }

    /// On quit: where the song is, so a restart mid-song carries on from there.
    pub fn save_media_resume(&self) {
        self.media.save_resume(Instant::now());
    }

    pub fn restart_app(&mut self) {
        self.store.save_settings();
        self.store.save_todos();
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).args(["--silent", "--restart"]).spawn();
        }
        qt::quit_app();
    }

    fn quit(&mut self) {
        self.store.save_settings();
        self.store.save_todos();
        qt::quit_app();
    }
}
