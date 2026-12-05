//! Home's weather (Open-Meteo, opt-in): the last reading, when to fetch the next one, and the JSON
//! Home and Settings show. The network side is `crate::weather`.
//!
//! Owns the reading and the fetch bookkeeping; the city and unit are settings, passed in.

use crate::services::{AppEvent, EventSink};
use crate::weather::{deg, describe, WeatherNow};
use serde_json::{json, Value};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// How often the weather is refreshed, and how soon after a failed fetch it tries again.
pub const WEATHER_REFRESH: Duration = Duration::from_secs(20 * 60);
pub const WEATHER_RETRY: Duration = Duration::from_secs(4 * 60);

pub struct WeatherState {
    reading: Option<WeatherNow>,
    due: Instant,
    loading: bool,
    error: String,
    /// bumped when the city or unit changes: an answer for the old one is dropped
    gen: u32,
    /// wall-clock time of the reading (Instant may not count the time asleep)
    fetched_at: Option<SystemTime>,
}

impl WeatherState {
    pub fn new(now: Instant) -> Self {
        Self {
            reading: None,
            // a few seconds after start: not in the way of the first frames
            due: now + Duration::from_secs(4),
            loading: false,
            error: String::new(),
            gen: 0,
            fetched_at: None,
        }
    }

    pub fn gen(&self) -> u32 {
        self.gen
    }

    /// Fetches in the background when it's due and a city is set (empty = off: nothing is asked).
    pub fn poll(&mut self, city: &str, fahrenheit: bool, now: Instant, sink: &EventSink) {
        let city = city.trim().to_string();
        if city.is_empty() || self.loading || now < self.due {
            return;
        }
        self.loading = true;
        let sink = sink.clone();
        let gen = self.gen;
        thread::spawn(move || {
            let res = crate::weather::fetch(&city, fahrenheit);
            sink.send(AppEvent::WeatherLoaded { gen, res });
        });
    }

    /// The city or unit changed: drop the old reading and fetch again now.
    pub fn reset(&mut self, now: Instant) {
        self.gen = self.gen.wrapping_add(1);
        self.loading = false;
        self.reading = None;
        self.error.clear();
        self.due = now;
    }

    /// A fetch answered. False when it was for a city / unit that has changed since.
    pub fn on_loaded(&mut self, gen: u32, res: Result<WeatherNow, String>, now: Instant) -> bool {
        if gen != self.gen {
            return false;
        }
        self.loading = false;
        match res {
            Ok(w) => {
                self.reading = Some(w);
                self.fetched_at = Some(SystemTime::now());
                self.error.clear();
                self.due = now + WEATHER_REFRESH;
            }
            Err(e) => {
                // keep showing the last reading for a while; retry sooner
                self.error = e;
                self.due = now + WEATHER_RETRY;
            }
        }
        true
    }

    /// The PC woke up (or a power broadcast came in): a reading that can be hours old is
    /// refreshed soon, once the network is up. A fresh one is left alone.
    pub fn on_resume(&mut self, now: Instant) {
        let stale = self.fetched_at.map_or(true, |t| {
            t.elapsed().map_or(true, |age| age >= Duration::from_secs(10 * 60))
        });
        let soon = now + Duration::from_secs(8);
        if stale && self.due > soon && !self.loading {
            self.due = soon;
        }
    }

    /// Home's weather chip: `{ show: false }` until there is a reading for the city that's set.
    pub fn home_json(&self, city: &str) -> Value {
        match &self.reading {
            Some(w) if !city.trim().is_empty() => {
                let (label, icon) = describe(w.code, w.is_day);
                let hilo = format!("H {} · L {}", deg(w.hi), deg(w.lo));
                let rain = w
                    .rain_chance
                    .filter(|&p| p >= 20)
                    .map(|p| format!("{}% rain", p))
                    .unwrap_or_default();
                let detail = if rain.is_empty() { hilo.clone() } else { format!("{} · {}", hilo, rain) };
                json!({
                    "show": true,
                    "temp": deg(w.temp),
                    "feels": deg(w.feels),
                    "label": label,
                    "icon": icon,
                    // the parts Home lays out ("H 32° · L 25°", "40% rain" or "")
                    "hilo": hilo,
                    "rain": rain,
                    "detail": detail,
                    "place": w.place,
                    "isDay": w.is_day,
                })
            }
            _ => json!({ "show": false }),
        }
    }

    /// Settings → Home → Weather: what the city resolved to, or why it didn't.
    pub fn status_text(&self, city: &str) -> String {
        if city.trim().is_empty() {
            "Off: type a city to show the weather on Home.".to_string()
        } else if let Some(w) = &self.reading {
            let (label, _) = describe(w.code, w.is_day);
            format!("{} · {} {}", w.place, deg(w.temp), label.to_lowercase())
        } else if !self.error.is_empty() {
            format!("Couldn't load: {}", self.error)
        } else {
            "Looking it up…".to_string()
        }
    }

    pub fn has_reading(&self) -> bool {
        self.reading.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading() -> WeatherNow {
        WeatherNow {
            place: "Jakarta, ID".into(),
            temp: 31.0,
            feels: 35.0,
            code: 0,
            is_day: true,
            hi: 33.0,
            lo: 25.0,
            rain_chance: Some(10),
        }
    }

    #[test]
    fn an_answer_for_an_old_city_is_dropped() {
        let t0 = Instant::now();
        let mut w = WeatherState::new(t0);
        let old = w.gen();
        w.reset(t0);
        assert!(!w.on_loaded(old, Ok(reading()), t0));
        assert!(!w.has_reading());
        assert!(w.on_loaded(w.gen(), Ok(reading()), t0));
        assert_eq!(w.home_json("Jakarta")["show"], json!(true));
        // no city: nothing shown even with a reading
        assert_eq!(w.home_json(" ")["show"], json!(false));
    }

    #[test]
    fn a_failed_fetch_keeps_the_reading_and_retries_sooner() {
        let t0 = Instant::now();
        let mut w = WeatherState::new(t0);
        w.on_loaded(0, Ok(reading()), t0);
        w.on_loaded(0, Err("offline".into()), t0);
        assert!(w.has_reading());
        assert_eq!(w.due, t0 + WEATHER_RETRY);
    }
}
