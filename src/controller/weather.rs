//! Home's weather (Open-Meteo): fetching, refreshing and the JSON QML shows.

use super::*;

impl AppController {
    /// Home's weather chip: `{ show: false }` until there is a reading for the city that's set.
    pub fn weather_json(&self) -> Value {
        use crate::weather::{deg, describe};
        match &self.weather {
            Some(w) if !self.store.s.weather_city.trim().is_empty() => {
                let (label, icon) = describe(w.code, w.is_day);
                let hilo = format!("H {} · L {}", deg(w.hi), deg(w.lo));
                let rain = w
                    .rain_chance
                    .filter(|&p| p >= 20)
                    .map(|p| format!("{}% rain", p))
                    .unwrap_or_default();
                let detail = if rain.is_empty() {
                    hilo.clone()
                } else {
                    format!("{} · {}", hilo, rain)
                };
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

    /// Fetches the weather in the background when it's due (and a city is set).
    pub fn maybe_fetch_weather(&mut self, now: Instant) {
        let city = self.store.s.weather_city.trim().to_string();
        if city.is_empty() || self.weather_loading || now < self.weather_due {
            return;
        }
        self.weather_loading = true;
        let f = self.store.s.weather_fahrenheit;
        let sink = self.sink.clone();
        let gen = self.weather_gen;
        thread::spawn(move || {
            let res = crate::weather::fetch(&city, f);
            sink.send(AppEvent::WeatherLoaded { gen, res });
        });
    }

    /// The city or unit changed: drop the old reading and fetch again now.
    pub fn reset_weather(&mut self) {
        self.weather_gen = self.weather_gen.wrapping_add(1);
        self.weather_loading = false;
        self.weather = None;
        self.weather_error.clear();
        self.weather_due = Instant::now();
        self.push_island();
        self.push_settings();
    }

}
