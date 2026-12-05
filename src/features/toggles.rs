//! Quick toggles: Caffeine (keep the PC awake) and party mode (the easter egg).
//!
//! Owns whether Caffeine is on (the Windows call is the caller's) and the party's timing.

use crate::features::toasts::{ToastEvent, PRI_SYSTEM};
use crate::theme::{ThemeTokens, RAINBOW};
use std::time::{Duration, Instant};

pub struct Toggles {
    caffeine: bool,
    party_until: Option<Instant>,
    /// bumped per party, so QML replays the confetti
    party_seed: i32,
}

impl Toggles {
    pub fn new() -> Self {
        Self { caffeine: false, party_until: None, party_seed: 1 }
    }

    pub fn caffeine(&self) -> bool {
        self.caffeine
    }

    pub fn set_caffeine(&mut self, on: bool) {
        self.caffeine = on;
    }

    pub fn party_active(&self, now: Instant) -> bool {
        self.party_until.is_some_and(|u| now < u)
    }

    /// A party is on or hasn't been noticed as over yet (the tick stays quick).
    pub fn party_pending(&self) -> bool {
        self.party_until.is_some()
    }

    pub fn party_seed(&self) -> i32 {
        self.party_seed
    }

    /// Starts a party (4.4 s). None while one is still going.
    pub fn start_party(&mut self, now: Instant) -> Option<i32> {
        if self.party_active(now) {
            return None;
        }
        self.party_until = Some(now + Duration::from_millis(4400));
        self.party_seed = self.party_seed.wrapping_add(1);
        Some(self.party_seed)
    }

    /// The party just ended: true once.
    pub fn party_ended(&mut self, now: Instant) -> bool {
        match self.party_until {
            Some(u) if now >= u => {
                self.party_until = None;
                true
            }
            _ => false,
        }
    }
}

pub fn caffeine_toast(on: bool, t: &ThemeTokens) -> ToastEvent {
    ToastEvent::system("caffeine", PRI_SYSTEM, 2200)
        .glyph("\u{E706}")
        .accent(if on { t.orange.to_qml() } else { t.raised.to_qml() })
        .title(if on { "Caffeine on" } else { "Caffeine off" })
        .subtitle(if on {
            "Your PC and screen stay awake"
        } else {
            "Sleep settings are back to normal"
        })
}

pub fn party_toast(user_name: &str) -> ToastEvent {
    let uname = user_name.trim();
    let title = if uname.is_empty() {
        "You found the secret!".to_string()
    } else {
        format!("You found the secret, {}!", uname)
    };
    ToastEvent::system("party", PRI_SYSTEM, 4200)
        .queueable()
        .glyph("\u{E734}")
        .accent(RAINBOW[5].to_qml())
        .title(title)
        .subtitle("Thanks for exploring")
}
