//! `GET /api/location?type=countries|search`: CountriesNow and Open-Meteo
//! geocoding, same JSON, timeouts and caching as `app/api/location/route.ts`.

use serde::Serialize;
use serde_json::Value;

use super::collate::locale_compare;
use super::js::{JsNumber, encode_uri_component};
use crate::host::{Host, Outbound};
use crate::http::{Request, Response};

const TIMEOUT_MS: u32 = 8_000;
const COUNTRIES_TTL_SECONDS: u32 = 86_400;
const SEARCH_MAX_BYTES: usize = 512 * 1024;

#[derive(Serialize)]
struct Country {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    iso2: Option<String>,
}

#[derive(Serialize)]
struct Place {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    admin1: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lat: Option<JsNumber>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lon: Option<JsNumber>,
}

#[derive(Serialize)]
struct UnknownType {
    error: &'static str,
}

/// The old failure answer: `null` with status 502.
fn failed() -> Response {
    Response::json(502, &Value::Null)
}

fn text(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

async fn countries(host: &dyn Host) -> Option<Vec<Country>> {
    let body = host
        .fetch_cached(
            "https://countriesnow.space/api/v0.1/countries/iso",
            TIMEOUT_MS,
            COUNTRIES_TTL_SECONDS,
        )
        .await
        .ok()?;
    let json: Value = serde_json::from_str(&body).ok()?;
    let mut list: Vec<Country> = json["data"]
        .as_array()?
        .iter()
        .map(|c| Country {
            name: text(&c["name"]),
            iso2: text(&c["Iso2"]),
        })
        .collect();
    // localeCompare on a missing name throws in JavaScript: a 502.
    if list.iter().any(|c| c.name.is_none()) {
        return None;
    }
    list.sort_by(|a, b| {
        locale_compare(
            a.name.as_deref().unwrap_or(""),
            b.name.as_deref().unwrap_or(""),
        )
    });
    Some(list)
}

/// `Err` = the fetch threw (502); a non-2xx answer is an empty list.
async fn search(host: &dyn Host, query: &str, iso2: &str) -> Result<Vec<Place>, ()> {
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=20&language=en&format=json",
        encode_uri_component(query)
    );
    let res = host
        .fetch(&Outbound::get(url, TIMEOUT_MS, SEARCH_MAX_BYTES))
        .await
        .map_err(|_| ())?;
    if !res.ok() {
        return Ok(Vec::new());
    }
    let json: Value = serde_json::from_slice(&res.body).map_err(|_| ())?;
    let empty = Vec::new();
    let results = json["results"].as_array().unwrap_or(&empty);
    let want = iso2.to_lowercase();
    let mut places = Vec::new();
    for r in results {
        // `r.country_code.toLowerCase()` throws when it is missing: a 502.
        let code = r["country_code"].as_str().ok_or(())?;
        if code.to_lowercase() != want {
            continue;
        }
        places.push(Place {
            name: text(&r["name"]),
            admin1: text(&r["admin1"]),
            lat: r["latitude"].as_f64().map(JsNumber),
            lon: r["longitude"].as_f64().map(JsNumber),
        });
        if places.len() == 8 {
            break;
        }
    }
    Ok(places)
}

/// Handle the request.
pub async fn location(host: &dyn Host, req: &Request) -> Response {
    match req.query("type").as_deref() {
        Some("countries") => match countries(host).await {
            Some(list) => {
                Response::json(200, &list).header("cache-control", "public, max-age=86400")
            }
            None => failed(),
        },
        Some("search") => {
            let query = req.query("query").unwrap_or_default();
            let iso2 = req.query("iso2").unwrap_or_default();
            if bookmarks_core::js::utf16_len(&query) < 2 || iso2.is_empty() {
                return Response::json(200, &Vec::<Place>::new());
            }
            match search(host, &query, &iso2).await {
                Ok(places) => Response::json(200, &places),
                Err(()) => failed(),
            }
        }
        _ => Response::json(
            400,
            &UnknownType {
                error: "unknown type",
            },
        ),
    }
}
