//! Outbound `fetch` with a timeout and a body byte cap.

use std::time::Duration;

use futures_util::StreamExt;
use futures_util::future::{Either, select};
use worker::wasm_bindgen::JsValue;
use worker::{AbortController, Delay, Fetch, Headers, Method, Request, RequestInit, Response};

use crate::host::{HostError, Inbound, Outbound};

/// Run `fut`, or give up after `ms` milliseconds.
pub async fn with_timeout<T>(ms: u32, fut: impl Future<Output = T>) -> Result<T, HostError> {
    let fut = Box::pin(fut);
    let delay = Box::pin(Delay::from(Duration::from_millis(u64::from(ms))));
    match select(fut, delay).await {
        Either::Left((value, _)) => Ok(value),
        Either::Right(((), _)) => Err(HostError::Timeout),
    }
}

/// Read at most `max` bytes of the body; true when there was more.
pub async fn read_capped(res: &mut Response, max: usize) -> worker::Result<(Vec<u8>, bool)> {
    let mut stream = res.stream()?;
    let mut body = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        let room = max - body.len();
        if chunk.len() > room {
            body.extend_from_slice(&chunk[..room]);
            return Ok((body, true));
        }
        body.extend_from_slice(&chunk);
    }
    Ok((body, false))
}

fn request(out: &Outbound) -> worker::Result<Request> {
    let headers = Headers::new();
    for (name, value) in &out.headers {
        headers.set(name, value)?;
    }
    let mut init = RequestInit::new();
    init.with_headers(headers)
        .with_method(if out.method == "POST" {
            Method::Post
        } else {
            Method::Get
        });
    if let Some(body) = &out.body {
        init.with_body(Some(JsValue::from_str(body)));
    }
    Request::new_with_init(&out.url, &init)
}

/// Send `out`; a timeout aborts the request.
pub async fn send(out: &Outbound) -> Result<Inbound, HostError> {
    let controller = AbortController::default();
    let req = request(out).map_err(|_| HostError::Upstream)?;
    let signal = controller.signal();
    let work = async {
        let mut res = Fetch::Request(req).send_with_signal(&signal).await?;
        let status = res.status_code();
        let (body, truncated) = read_capped(&mut res, out.max_bytes).await?;
        Ok::<_, worker::Error>(Inbound {
            status,
            body,
            truncated,
        })
    };
    match with_timeout(out.timeout_ms, work).await {
        Ok(Ok(inbound)) => Ok(inbound),
        Ok(Err(_)) => Err(HostError::Upstream),
        Err(e) => {
            controller.abort();
            Err(e)
        }
    }
}
