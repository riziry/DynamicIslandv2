//! The battery: the last reading, and the notes it deserves (charging / on battery, low,
//! critical), each said once per discharge.
//!
//! Owns the reading and the "already warned" flags. Reading the battery is the caller's
//! (`services::power_sys::query_battery`), as is showing the toasts.

use crate::features::toasts::{ToastEvent, PRI_CHARGING, PRI_SYSTEM, PRI_URGENT};
use crate::services::power_sys::BatteryInfo;
use crate::store::AppSettings;
use crate::theme::ThemeTokens;

/// A note about the battery to show.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum BatteryNote {
    Charging,
    OnBattery,
    Critical,
    Low,
}

pub struct PowerState {
    battery: BatteryInfo,
    /// was the charger in at the last reading (None: no reading yet)
    last_ac: Option<bool>,
    low_warned: bool,
    crit_warned: bool,
}

/// What a new reading changed.
pub struct PowerUpdate {
    /// notes to show, in order
    pub notes: Vec<BatteryNote>,
    /// the percentage or the charger state moved (the pill's battery shows it)
    pub changed: bool,
}

impl PowerState {
    pub fn new(b: BatteryInfo) -> Self {
        Self { battery: b, last_ac: Some(b.ac_online), low_warned: false, crit_warned: false }
    }

    pub fn battery(&self) -> BatteryInfo {
        self.battery
    }

    /// Takes a new reading. None on a PC without a battery (nothing to say or show).
    pub fn update(&mut self, b: BatteryInfo, s: &AppSettings) -> Option<PowerUpdate> {
        let prev = self.battery;
        self.battery = b;
        if b.no_battery {
            return None;
        }
        let mut notes = Vec::new();
        match self.last_ac {
            Some(was_ac) if was_ac != b.ac_online => {
                self.last_ac = Some(b.ac_online);
                if b.ac_online {
                    // plugged in: the next discharge warns again
                    self.low_warned = false;
                    self.crit_warned = false;
                }
                if s.ev_charging {
                    notes.push(if b.ac_online { BatteryNote::Charging } else { BatteryNote::OnBattery });
                }
            }
            Some(_) => {}
            None => self.last_ac = Some(b.ac_online),
        }
        if !b.ac_online && s.ev_low_battery {
            if b.percent <= s.critical_battery && !self.crit_warned {
                self.crit_warned = true;
                notes.push(BatteryNote::Critical);
            } else if b.percent <= s.low_battery && !self.low_warned {
                self.low_warned = true;
                notes.push(BatteryNote::Low);
            }
        }
        Some(PowerUpdate {
            notes,
            changed: prev.percent != b.percent || prev.ac_online != b.ac_online,
        })
    }

    /// The toast for a note about the current reading.
    pub fn toast(&self, note: BatteryNote, t: &ThemeTokens, s: &AppSettings) -> ToastEvent {
        let b = self.battery;
        match note {
            BatteryNote::Charging => ToastEvent::new("power", "charging", PRI_CHARGING, 3200)
                .glyph("\u{E945}")
                .accent(t.green.to_qml())
                .title("Charging")
                .value((b.percent as f64) / 100.0, format!("{}%", b.percent)),
            BatteryNote::OnBattery => ToastEvent::system("power", PRI_CHARGING, 3000)
                .glyph("\u{E83F}")
                .accent(if b.percent <= s.low_battery { t.red.to_qml() } else { t.hover.to_qml() })
                .title("On battery")
                .subtitle(format!("{}% left", b.percent)),
            BatteryNote::Critical => ToastEvent::system("battery", PRI_URGENT, 0)
                .queueable()
                .glyph("\u{E850}")
                .accent(t.red.to_qml())
                .title(format!("Battery critical · {}%", b.percent))
                .subtitle("Plug in your charger now"),
            BatteryNote::Low => ToastEvent::system("battery", PRI_SYSTEM, s.system_ms.max(1500) as u64)
                .queueable()
                .glyph("\u{E851}")
                .accent(t.orange.to_qml())
                .title(format!("Battery low · {}%", b.percent))
                .subtitle("Consider plugging in"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(percent: i32, ac: bool) -> BatteryInfo {
        BatteryInfo { no_battery: false, percent, ac_online: ac }
    }

    #[test]
    fn warns_once_per_discharge() {
        let mut s = AppSettings::default();
        s.ev_charging = true;
        s.ev_low_battery = true;
        s.low_battery = 20;
        s.critical_battery = 10;
        let mut p = PowerState::new(b(50, true));
        assert_eq!(p.update(b(50, false), &s).unwrap().notes, vec![BatteryNote::OnBattery]);
        assert_eq!(p.update(b(19, false), &s).unwrap().notes, vec![BatteryNote::Low]);
        assert!(p.update(b(18, false), &s).unwrap().notes.is_empty());
        assert_eq!(p.update(b(9, false), &s).unwrap().notes, vec![BatteryNote::Critical]);
        assert_eq!(p.update(b(9, true), &s).unwrap().notes, vec![BatteryNote::Charging]);
        // unplugged again: warned again
        let u = p.update(b(9, false), &s).unwrap();
        assert_eq!(u.notes, vec![BatteryNote::OnBattery, BatteryNote::Critical]);
    }
}
