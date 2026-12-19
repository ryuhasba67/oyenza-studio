//! The weather beside the idle clock, from Open-Meteo (no key, no account),
//! asked every half hour. Fork: the place is fixed to Ha Dong, Ha Noi, as a
//! desktop PC has no reliable location.

use crate::events::{AppEvent, EventSink};
use crate::services::http;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(30 * 60);
/// Ha Dong, Ha Noi.
const PLACE: (f64, f64) = (20.96, 105.77);
const RETRY: Duration = Duration::from_secs(10 * 60);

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weather {
    pub temp_c: i16,
    pub sky: Sky,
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
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let now = v.get("current")?;
    let temp = now.get("temperature_2m")?.as_f64()?;
    let code = now.get("weather_code")?.as_i64()?;
    let day = now.get("is_day").and_then(|d| d.as_i64()).unwrap_or(1) == 1;
    Some(Weather { temp_c: temp.round() as i16, sky: sky(code, day) })
}

pub fn start(sink: EventSink) {
    let _ = std::thread::Builder::new().name("poni-weather".into()).spawn(move || {
        let _com = http::MtaGuard::new();
        loop {
            let (lat, lon) = PLACE;
            let url = format!(
                "https://api.open-meteo.com/v1/forecast?latitude={lat:.2}&longitude={lon:.2}&current=temperature_2m,weather_code,is_day"
            );
            let wait = match http::get(&url, "OyenzaStudio-fork").ok().filter(|(s, _)| *s == 200).and_then(|(_, b)| parse(&b)) {
                Some(w) => {
                    sink.send(AppEvent::Weather(w));
                    EVERY
                }
                None => RETRY,
            };
            std::thread::sleep(wait);
        }
    });
}
