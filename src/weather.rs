// Current weather for the Home page, from Open-Meteo (free, no API key). Nothing is fetched until
// the user types a city in Settings → Home; the city goes to Open-Meteo's geocoder once, then only
// its coordinates are sent.
use crate::app_info::{http_agent_builder, USER_AGENT};
use serde_json::Value;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct WeatherNow {
    /// "Jakarta, ID"
    pub place: String,
    pub temp: f64,
    pub feels: f64,
    pub code: i32,
    pub is_day: bool,
    pub hi: f64,
    pub lo: f64,
    /// chance of rain today, 0..100 (None when the forecast doesn't say)
    pub rain_chance: Option<i32>,
}

struct Place {
    query: String,
    lat: f64,
    lon: f64,
    label: String,
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        http_agent_builder()
            .timeout_connect(Duration::from_secs(8))
            .timeout(Duration::from_secs(15))
            .user_agent(USER_AGENT)
            .build()
    })
}

fn get_json(url: &str) -> Result<Value, String> {
    agent()
        .get(url)
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("weather service answered {}", code),
            ureq::Error::Transport(_) => "no connection to the weather service".to_string(),
        })?
        .into_json::<Value>()
        .map_err(|_| "unreadable weather data".to_string())
}

/// The city typed in Settings → coordinates (remembered for the session: the geocoder is asked
/// once per city, not on every refresh).
fn locate(city: &str) -> Result<(f64, f64, String), String> {
    static CACHE: OnceLock<Mutex<Option<Place>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    let key = city.trim().to_lowercase();
    if let Some(p) = cache.lock().ok().and_then(|g| {
        g.as_ref()
            .filter(|p| p.query == key)
            .map(|p| (p.lat, p.lon, p.label.clone()))
    }) {
        return Ok(p);
    }
    // "Bandung, ID" / "Paris, France": the geocoder wants the bare name; the rest picks the match
    let mut parts = city.split(',').map(|s| s.trim()).filter(|s| !s.is_empty());
    let name = parts.next().unwrap_or("").to_string();
    let hint = parts.next().map(|s| s.to_lowercase());
    if name.is_empty() {
        return Err("no city set".into());
    }
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=10&language=en&format=json",
        urlencoding::encode(&name)
    );
    let v = get_json(&url)?;
    let results = v["results"].as_array().cloned().unwrap_or_default();
    let pick = results
        .iter()
        .find(|r| {
            hint.as_deref().is_some_and(|h| {
                ["country_code", "country", "admin1"]
                    .iter()
                    .any(|k| r[*k].as_str().is_some_and(|s| s.to_lowercase() == h))
            })
        })
        .or_else(|| results.first())
        .ok_or_else(|| format!("couldn't find \"{}\"", city.trim()))?;
    let lat = pick["latitude"].as_f64().ok_or("bad place data")?;
    let lon = pick["longitude"].as_f64().ok_or("bad place data")?;
    let mut label = pick["name"].as_str().unwrap_or(&name).to_string();
    if let Some(cc) = pick["country_code"].as_str() {
        label = format!("{}, {}", label, cc.to_uppercase());
    }
    if let Ok(mut g) = cache.lock() {
        *g = Some(Place {
            query: key,
            lat,
            lon,
            label: label.clone(),
        });
    }
    Ok((lat, lon, label))
}

pub fn fetch(city: &str, fahrenheit: bool) -> Result<WeatherNow, String> {
    let (lat, lon, place) = locate(city)?;
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}\
         &current=temperature_2m,apparent_temperature,weather_code,is_day\
         &daily=temperature_2m_max,temperature_2m_min,precipitation_probability_max\
         &forecast_days=1&timezone=auto{}",
        lat,
        lon,
        if fahrenheit {
            "&temperature_unit=fahrenheit"
        } else {
            ""
        }
    );
    let v = get_json(&url)?;
    let cur = &v["current"];
    let day = &v["daily"];
    let first = |k: &str| day[k].as_array().and_then(|a| a.first()).and_then(|x| x.as_f64());
    Ok(WeatherNow {
        place,
        temp: cur["temperature_2m"].as_f64().ok_or("no temperature in the forecast")?,
        feels: cur["apparent_temperature"].as_f64().unwrap_or(f64::NAN),
        code: cur["weather_code"].as_i64().unwrap_or(0) as i32,
        is_day: cur["is_day"].as_i64().unwrap_or(1) == 1,
        hi: first("temperature_2m_max").unwrap_or(f64::NAN),
        lo: first("temperature_2m_min").unwrap_or(f64::NAN),
        rain_chance: first("precipitation_probability_max").map(|p| p.round() as i32),
    })
}

/// WMO weather code → (short description, icon name for qml FluentIcon)
pub fn describe(code: i32, is_day: bool) -> (&'static str, &'static str) {
    match code {
        0 => ("Clear", if is_day { "sun" } else { "moon" }),
        1 => ("Mostly clear", if is_day { "sun" } else { "moon" }),
        2 => ("Partly cloudy", if is_day { "cloud-sun" } else { "cloud-moon" }),
        3 => ("Cloudy", "cloud"),
        45 | 48 => ("Fog", "fog"),
        51 | 53 | 55 => ("Drizzle", "rain"),
        56 | 57 => ("Freezing drizzle", "rain"),
        61 => ("Light rain", "rain"),
        63 => ("Rain", "rain"),
        65 => ("Heavy rain", "rain"),
        66 | 67 => ("Freezing rain", "rain"),
        71 | 73 | 75 | 77 => ("Snow", "snow"),
        80 | 81 => ("Showers", "rain"),
        82 => ("Heavy showers", "rain"),
        85 | 86 => ("Snow showers", "snow"),
        95 | 96 | 99 => ("Thunderstorm", "storm"),
        _ => ("—", "cloud"),
    }
}

/// "27°" (no unit letter: the setting says which)
pub fn deg(t: f64) -> String {
    if t.is_finite() {
        // -0.4 rounds to "-0": show 0
        let r = t.round();
        format!("{}°", if r == 0.0 { 0.0 } else { r })
    } else {
        "–".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degrees_round_and_never_show_minus_zero() {
        assert_eq!(deg(27.4), "27°");
        assert_eq!(deg(27.5), "28°");
        assert_eq!(deg(-0.4), "0°");
        assert_eq!(deg(-3.6), "-4°");
        assert_eq!(deg(f64::NAN), "–");
    }

    // talks to Open-Meteo: `cargo test live_weather -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_weather() {
        let w = fetch("Paris, FR", false).expect("fetch");
        println!("{:?} {:?}", w, describe(w.code, w.is_day));
        assert!(w.place.ends_with(", FR"));
        assert!(w.temp > -50.0 && w.temp < 60.0);
    }

    #[test]
    fn night_codes_use_the_moon() {
        assert_eq!(describe(0, false).1, "moon");
        assert_eq!(describe(2, true).1, "cloud-sun");
        assert_eq!(describe(95, true).0, "Thunderstorm");
    }
}
