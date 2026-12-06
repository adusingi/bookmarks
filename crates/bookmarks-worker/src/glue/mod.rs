//! The Workers runtime glue (wasm32 only): convert requests and responses,
//! and implement [`crate::host::Host`] over D1, `fetch`, the Cache API and
//! the rate limiter. Kept small on purpose; the logic lives in plain, tested
//! modules.

mod host;
mod net;

use worker::{Context, Env, Headers, ResponseBuilder, event};

use crate::http::{self, MAX_BODY_BYTES};
use crate::router;

#[event(fetch)]
async fn fetch(
    mut req: worker::Request,
    env: Env,
    ctx: Context,
) -> worker::Result<worker::Response> {
    let url = req.url()?;
    let method = req.method().to_string();
    let headers: Vec<(String, String)> = req.headers().entries().collect();
    let declared = req
        .headers()
        .get("content-length")?
        .and_then(|v| v.parse::<usize>().ok());
    // Only API writes read a body, and never more than MAX_BODY_BYTES: a
    // larger declared body becomes a "too large" marker without reading it.
    let body = if matches!(method.as_str(), "GET" | "HEAD" | "OPTIONS") {
        Vec::new()
    } else if declared.is_some_and(|n| n > MAX_BODY_BYTES) {
        vec![0; MAX_BODY_BYTES + 1]
    } else {
        req.bytes().await?
    };
    let plain = http::Request {
        method,
        url,
        body,
        headers,
    };
    let host = host::WorkerHost::new(&env, &ctx);
    to_worker(router::handle(&host, &plain).await)
}

fn to_worker(res: http::Response) -> worker::Result<worker::Response> {
    let headers = Headers::new();
    for (name, value) in &res.headers {
        headers.append(name, value)?;
    }
    let builder = ResponseBuilder::new()
        .with_status(res.status)
        .with_headers(headers);
    // 204 must have a null body, not an empty one.
    Ok(if res.body.is_empty() {
        builder.empty()
    } else {
        builder.fixed(res.body)
    })
}
