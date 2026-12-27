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
/// Dương Nội, Hà Nội.
const PLACE: (f64, f64) = (20.972, 105.745);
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

/// World Weather Online codes (wttr.in), folded to the same skies.
fn sky_wwo(code: i64, day: bool) -> Sky {
    match code {
        113 if day => Sky::Clear,
        113 => Sky::Night,
        200 | 386 | 389 | 392 | 395 => Sky::Storm,
        179 | 227 | 230 | 323 | 326 | 329 | 332 | 335 | 338 | 350 | 368 | 371 | 374 | 377 => Sky::Snow,
        176 | 263 | 266 | 281 | 284 | 293 | 296 | 299 | 302 | 305 | 308 | 311 | 314 | 317 | 320 | 353 | 356 | 359 | 362 | 365 => Sky::Rain,
        _ => Sky::Cloudy,
    }
}

/// wttr.in's JSON, the fallback when the first service can't be reached.
fn parse_wttr(body: &str) -> Option<Weather> {
    use poni_core::datetime::{days_from_civil, weekday_from_days};
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let cur = v.get("current_condition")?.get(0)?;
    let num = |k: &str| cur.get(k).and_then(|x| x.as_str()).and_then(|x| x.parse::<f64>().ok());
    let code = cur.get("weatherCode")?.as_str()?.parse::<i64>().ok()?;
    // "2026-12-20 11:30 PM": night from six in the evening to six in the morning.
    let when = cur.get("localObsDateTime").and_then(|x| x.as_str()).unwrap_or_default();
    let hour = when.split_whitespace().nth(1).and_then(|t| t.split(':').next()).and_then(|h| h.parse::<u32>().ok()).unwrap_or(12) % 12
        + if when.ends_with("PM") { 12 } else { 0 };
    let day = (6..18).contains(&hour);
    let mut days = [Day { weekday: 0, high: 0, low: 0, sky: Sky::Cloudy }; DAYS];
    let mut days_n = 0;
    for d in v.get("weather").and_then(|w| w.as_array()).into_iter().flatten().take(DAYS) {
        let text = |k: &str| d.get(k).and_then(|x| x.as_str()).and_then(|x| x.parse::<f64>().ok());
        let mut part = d.get("date").and_then(|x| x.as_str()).unwrap_or_default().split('-').filter_map(|p| p.parse::<i64>().ok());
        let (Some(y), Some(m), Some(dd)) = (part.next(), part.next(), part.next()) else { continue };
        let noon = d.get("hourly").and_then(|h| h.get(4)).and_then(|h| h.get("weatherCode")).and_then(|c| c.as_str()).and_then(|c| c.parse::<i64>().ok()).unwrap_or(119);
        days[days_n] = Day {
            weekday: weekday_from_days(days_from_civil(y as i32, m as u8, dd as u8)),
            high: text("maxtempC").unwrap_or(0.0).round() as i16,
            low: text("mintempC").unwrap_or(0.0).round() as i16,
            sky: sky_wwo(noon, true),
        };
        days_n += 1;
    }
    Some(Weather {
        temp_c: num("temp_C")?.round() as i16,
        feels_c: num("FeelsLikeC").or_else(|| num("temp_C")).unwrap_or(0.0).round() as i16,
        humidity: num("humidity").unwrap_or(0.0).round().clamp(0.0, 100.0) as u8,
        wind_kmh: num("windspeedKmph").unwrap_or(0.0).round().clamp(0.0, 255.0) as u8,
        sky: sky_wwo(code, day),
        days,
        days_n,
    })
}

/// Ask Open-Meteo first, then wttr.in. The error names what each said.
fn fetch() -> Result<Weather, String> {
    let (lat, lon) = PLACE;
    let sources: [(&str, String, fn(&str) -> Option<Weather>); 2] = [
        (
            "open-meteo",
            format!("https://api.open-meteo.com/v1/forecast?latitude={lat:.3}&longitude={lon:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days=5&timezone=auto"),
            parse,
        ),
        ("wttr.in", format!("https://wttr.in/{lat},{lon}?format=j1"), parse_wttr),
    ];
    let mut said = Vec::new();
    for (name, url, read) in sources {
        match http::get(&url, "OyenzaStudio-fork") {
            Ok((200, body)) => match read(&body) {
                Some(w) => return Ok(w),
                None => said.push(format!("{name}: unreadable")),
            },
            Ok((status, _)) => said.push(format!("{name}: HTTP {status}")),
            Err(e) => said.push(format!("{name}: {e}")),
        }
    }
    Err(said.join("; "))
}

/// A single fetch when weather is visible and due. The app's existing minute
/// wake drives this, so there is no sleeping weather thread or network timer.
pub fn refresh_if_due(sink: EventSink) {
    use std::sync::Mutex;
    use std::time::Instant;
    struct State { next: Option<Instant>, fetching: bool, failures: u32 }
    static STATE: Mutex<State> = Mutex::new(State { next: None, fetching: false, failures: 0 });
    let Ok(mut state) = STATE.lock() else { return };
    if state.fetching || state.next.is_some_and(|next| Instant::now() < next) { return; }
    state.fetching = true;
    drop(state);
    if std::thread::Builder::new().name("poni-weather".into()).spawn(move || {
        let _com = http::MtaGuard::new();
        let result = fetch();
        let Ok(mut state) = STATE.lock() else { return };
        let wait = match result {
            Ok(w) => {
                set_problem("");
                sink.send(AppEvent::Weather(w));
                state.failures = 0;
                EVERY
            }
            Err(why) => {
                set_problem(&why);
                crate::pwarn!("weather: {why}");
                retry(&mut state.failures)
            }
        };
        state.next = Some(Instant::now() + wait);
        state.fetching = false;
    }).is_err() {
        if let Ok(mut state) = STATE.lock() { state.fetching = false; state.next = Some(Instant::now() + Duration::from_secs(60)); }
    }
}
