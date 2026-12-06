//! `GET /api/weather?lat=&lon=`: Open-Meteo plus a Nominatim city name,
//! same JSON, timeouts and caching as `app/api/weather/route.ts`.

use bookmarks_core::decode_wmo;
use futures_util::future::join;
use serde::Serialize;
use serde_json::Value;

use super::js::{self, JsNumber};
use crate::host::{Host, Outbound};
use crate::http::{Request, Response};

const METEO_TIMEOUT_MS: u32 = 8_000;
const METEO_TTL_SECONDS: u32 = 1800;
const CITY_TIMEOUT_MS: u32 = 5_000;
const CITY_MAX_BYTES: usize = 256 * 1024;

#[derive(Serialize)]
struct Payload {
    temperature: Option<JsNumber>,
    label: Option<&'static str>,
    icon: Option<&'static str>,
    city: Option<String>,
}

const EMPTY: Payload = Payload {
    temperature: None,
    label: None,
    icon: None,
    city: None,
};

/// The Nominatim city name: `city ?? town ?? village ?? county ?? null`.
async fn city(host: &dyn Host, lat: &str, lon: &str) -> Option<String> {
    let url =
        format!("https://nominatim.openstreetmap.org/reverse?lat={lat}&lon={lon}&format=json");
    let req =
        Outbound::get(url, CITY_TIMEOUT_MS, CITY_MAX_BYTES).header("user-agent", "bookmarks/1.0");
    let res = host.fetch(&req).await.ok()?;
    if !res.ok() {
        return None;
    }
    let data: Value = serde_json::from_slice(&res.body).ok()?;
    let address = &data["address"];
    ["city", "town", "village", "county"]
        .iter()
        .find_map(|k| address[*k].as_str().map(str::to_owned))
}

/// The label of a WMO code as JavaScript looked it up (`WMO[code]`): a
/// missing or non-integral code is not in the table.
fn wmo(code: &Value) -> (&'static str, &'static str) {
    #[allow(clippy::cast_possible_truncation)]
    let code = code
        .as_f64()
        .filter(|c| c.fract() == 0.0)
        .map_or(-1, |c| c as i64);
    let w = decode_wmo(code);
    (w.label, w.icon)
}

/// Handle the request; `WEATHER_LAT`/`WEATHER_LON` are the defaults.
pub async fn weather(host: &dyn Host, req: &Request) -> Response {
    let lat = req
        .query("lat")
        .or_else(|| host.var("WEATHER_LAT"))
        .unwrap_or_default();
    let lon = req
        .query("lon")
        .or_else(|| host.var("WEATHER_LON"))
        .unwrap_or_default();
    if lat.is_empty() || lon.is_empty() {
        return Response::json(200, &EMPTY);
    }
    let meteo_url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}\
         &current=temperature_2m,weathercode&timezone=auto"
    );
    let (meteo, city) = join(
        host.fetch_cached(&meteo_url, METEO_TIMEOUT_MS, METEO_TTL_SECONDS),
        city(host, &lat, &lon),
    )
    .await;
    let current = meteo
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .map(|json| json["current"].clone())
        .filter(Value::is_object);
    let Some(current) = current else {
        return Response::json(200, &EMPTY);
    };
    let temperature = current["temperature_2m"]
        .as_f64()
        .map_or(f64::NAN, js::round);
    let (label, icon) = wmo(&current["weathercode"]);
    let payload = Payload {
        temperature: Some(JsNumber(temperature)),
        label: Some(label),
        icon: Some(icon),
        city,
    };
    Response::json(200, &payload).header("cache-control", "public, max-age=1800, s-maxage=1800")
}
