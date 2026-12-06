//! WMO weather codes (Open-Meteo `weathercode`) to the board's label and
//! icon, as in `app/api/weather/route.ts`.

use schemars::JsonSchema;
use serde::Serialize;

/// A label and a one-character icon for the weather badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub struct WeatherLabel {
    /// Lower-case words, for example `light rain`.
    pub label: &'static str,
    /// One symbol: ☀ ⛅ ☁ ❄ or ⚡ (no emoji variation selector).
    pub icon: &'static str,
}

const SUN: &str = "\u{2600}";
const SUN_CLOUD: &str = "\u{26C5}";
const CLOUD: &str = "\u{2601}";
const SNOW: &str = "\u{2744}";
const BOLT: &str = "\u{26A1}";

const fn w(label: &'static str, icon: &'static str) -> WeatherLabel {
    WeatherLabel { label, icon }
}

/// Decode a WMO weather code. Unknown codes give `cloudy` ☁.
#[must_use]
pub fn decode_wmo(code: i64) -> WeatherLabel {
    match code {
        0 => w("clear", SUN),
        1 => w("mostly clear", SUN),
        2 => w("partly cloudy", SUN_CLOUD),
        3 => w("overcast", CLOUD),
        45 | 48 => w("foggy", CLOUD),
        51 => w("light drizzle", CLOUD),
        53 | 55 => w("drizzle", CLOUD),
        61 => w("light rain", CLOUD),
        63 => w("rain", CLOUD),
        65 => w("heavy rain", CLOUD),
        71 => w("light snow", SNOW),
        73 => w("snow", SNOW),
        75 => w("heavy snow", SNOW),
        77 => w("sleet", SNOW),
        80 | 81 => w("showers", CLOUD),
        82 => w("heavy showers", CLOUD),
        85 | 86 => w("snow showers", SNOW),
        95 | 96 | 99 => w("thunderstorm", BOLT),
        _ => w("cloudy", CLOUD),
    }
}
