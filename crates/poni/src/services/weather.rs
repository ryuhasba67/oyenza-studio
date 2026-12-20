//! The weather beside the idle clock, from Open-Meteo (no key, no account),
//! asked every half hour. Fork: the place is fixed to Ha Dong, Ha Noi, as a
//! desktop PC has no reliable location.

use crate::events::{AppEvent, EventSink};
use crate::services::http;
use std::time::Duration;

/// Why the last fetch failed, for the Home page to say.
static PROBLEM: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

pub fn problem() -> String {
    PROBLEM.lock().map(|p| p.clone()).unwrap_or_default()
}

fn set_problem(why: &str) {
    if let Ok(mut p) = PROBLEM.lock() {
        *p = why.to_owned();
    }
}

const EVERY: Duration = Duration::from_secs(30 * 60);
/// Ha Dong, Ha Noi.
const PLACE: (f64, f64) = (20.96, 105.77);
/// 20 s, then a minute, then every five.
fn retry(failures: &mut u32) -> Duration {
    *failures += 1;
    match *failures {
        1 => Duration::from_secs(20),
        2 => Duration::from_secs(60),
        _ => Duration::from_secs(5 * 60),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Night,
    Cloudy,
    Rain,
    Snow,
    Storm,
}

impl Sky {
    pub fn icon(self) -> crate::icons::Icon {
        use crate::icons::Icon;
        match self {
            Sky::Clear => Icon::Sun,
            Sky::Night => Icon::Moon,
            Sky::Cloudy => Icon::Cloud,
            Sky::Rain => Icon::Rain,
            Sky::Snow => Icon::Snow,
            Sky::Storm => Icon::Storm,
        }
    }
}

/// One day of the forecast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    /// 0 = Sunday … 6 = Saturday.
    pub weekday: u8,
    pub high: i16,
    pub low: i16,
    pub sky: Sky,
}

pub const DAYS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weather {
    pub temp_c: i16,
    pub feels_c: i16,
    pub humidity: u8,
    pub wind_kmh: u8,
    pub sky: Sky,
    /// Today and the days after it; `days_n` of them are real.
    pub days: [Day; DAYS],
    pub days_n: usize,
}

/// WMO weather codes, folded to the few skies the island draws.
fn sky(code: i64, day: bool) -> Sky {
    match code {
        0 | 1 if day => Sky::Clear,
        0 | 1 => Sky::Night,
        51..=67 | 80..=82 => Sky::Rain,
        71..=77 | 85 | 86 => Sky::Snow,
        95..=99 => Sky::Storm,
        _ => Sky::Cloudy,
    }
}

fn parse(body: &str) -> Option<Weather> {
    use poni_core::datetime::{days_from_civil, weekday_from_days};
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let now = v.get("current")?;
    let num = |k: &str| now.get(k).and_then(|x| x.as_f64());
    let code = now.get("weather_code")?.as_i64()?;
    let day = now.get("is_day").and_then(|d| d.as_i64()).unwrap_or(1) == 1;
    let mut days = [Day { weekday: 0, high: 0, low: 0, sky: Sky::Cloudy }; DAYS];
    let mut days_n = 0;
    if let Some(daily) = v.get("daily") {
        let list = |k: &str| daily.get(k).and_then(|a| a.as_array()).cloned().unwrap_or_default();
        let (time, codes, hi, lo) = (list("time"), list("weather_code"), list("temperature_2m_max"), list("temperature_2m_min"));
        for i in 0..time.len().min(codes.len()).min(hi.len()).min(lo.len()).min(DAYS) {
            let date = time[i].as_str().unwrap_or_default();
            let mut part = date.split('-').filter_map(|p| p.parse::<i64>().ok());
            let (Some(y), Some(m), Some(d)) = (part.next(), part.next(), part.next()) else { continue };
            days[days_n] = Day {
                weekday: weekday_from_days(days_from_civil(y as i32, m as u8, d as u8)),
                high: hi[i].as_f64().unwrap_or(0.0).round() as i16,
                low: lo[i].as_f64().unwrap_or(0.0).round() as i16,
                sky: sky(codes[i].as_i64().unwrap_or(3), true),
            };
            days_n += 1;
        }
    }
    Some(Weather {
        temp_c: num("temperature_2m")?.round() as i16,
        feels_c: num("apparent_temperature").unwrap_or_else(|| num("temperature_2m").unwrap_or(0.0)).round() as i16,
        humidity: num("relative_humidity_2m").unwrap_or(0.0).round().clamp(0.0, 100.0) as u8,
        wind_kmh: num("wind_speed_10m").unwrap_or(0.0).round().clamp(0.0, 255.0) as u8,
        sky: sky(code, day),
        days,
        days_n,
    })
}

pub fn start(sink: EventSink) {
    let _ = std::thread::Builder::new().name("poni-weather".into()).spawn(move || {
        let _com = http::MtaGuard::new();
        let mut failures = 0u32;
        loop {
            let (lat, lon) = PLACE;
            let url = format!(
                "https://api.open-meteo.com/v1/forecast?latitude={lat:.2}&longitude={lon:.2}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days=5&timezone=auto"
            );
            let wait = match http::get(&url, "OyenzaStudio-fork") {
                Ok((200, body)) => match parse(&body) {
                    Some(w) => {
                        set_problem("");
                        sink.send(AppEvent::Weather(w));
                        failures = 0;
                        EVERY
                    }
                    None => {
                        set_problem("the forecast could not be read");
                        retry(&mut failures)
                    }
                },
                Ok((status, _)) => {
                    set_problem(&format!("the forecast server answered {status}"));
                    retry(&mut failures)
                }
                Err(e) => {
                    set_problem(&format!("no connection ({e})"));
                    retry(&mut failures)
                }
            };
            if !problem().is_empty() {
                crate::pwarn!("weather: {}", problem());
            }
            std::thread::sleep(wait);
        }
    });
}
