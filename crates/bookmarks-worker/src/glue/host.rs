//! [`Host`] over the Workers runtime: D1, `fetch`, the Cache API, the rate
//! limiter, the clock and Worker variables.

use async_trait::async_trait;
use worker::js_sys;
use worker::wasm_bindgen::JsValue;
use worker::{
    AnalyticsEngineDataPointBuilder, Cache, Context, D1Database, Env, ResponseBuilder,
    console_error, console_log,
};

use super::net;
use crate::host::{Host, HostError, Inbound, Outbound, Row, SqlValue};
use crate::usage::DataPoint;

/// D1 database binding.
const DB_BINDING: &str = "DB";
/// Rate Limiting binding of the APIs.
const RATE_LIMIT_BINDING: &str = "API_RATE_LIMITER";
/// Rate Limiting binding of the sign-in routes.
const AUTH_RATE_LIMIT_BINDING: &str = "AUTH_RATE_LIMITER";
/// Workers Analytics Engine binding of the usage data points (ticket 09).
const USAGE_BINDING: &str = "BOOKMARKS_USAGE";

/// The platform services of one request.
pub struct WorkerHost<'a> {
    env: &'a Env,
    ctx: &'a Context,
}

impl<'a> WorkerHost<'a> {
    /// Wrap the request's environment and context.
    pub fn new(env: &'a Env, ctx: &'a Context) -> Self {
        Self { env, ctx }
    }

    async fn limit(&self, binding: &str, key: &str) -> Result<bool, HostError> {
        let limiter = self
            .env
            .rate_limiter(binding)
            .map_err(|e| fail(HostError::Storage, "rate limiter binding", &e))?;
        let outcome = limiter
            .limit(key.to_owned())
            .await
            .map_err(|e| fail(HostError::Storage, "rate limiter", &e))?;
        Ok(outcome.success)
    }

    fn db(&self) -> Result<D1Database, HostError> {
        self.env
            .d1(DB_BINDING)
            .map_err(|e| fail(HostError::Storage, "d1 binding", &e))
    }
}

/// Log the detail of a platform failure and return the opaque error.
fn fail(kind: HostError, what: &str, err: &dyn std::fmt::Display) -> HostError {
    console_error!("{what}: {err}");
    kind
}

/// A D1 error: a constraint failure is told apart from other failures.
fn d1_error(what: &str, err: &worker::Error) -> HostError {
    let text = err.to_string();
    let kind = if text.to_ascii_lowercase().contains("constraint failed") {
        HostError::Constraint
    } else {
        HostError::Storage
    };
    fail(kind, what, &text)
}

fn js_params(params: &[SqlValue]) -> Vec<JsValue> {
    params
        .iter()
        .map(|p| match p {
            SqlValue::Null => JsValue::NULL,
            // Ids stay below 2^53, so the f64 is exact.
            #[allow(clippy::cast_precision_loss)]
            SqlValue::Integer(n) => JsValue::from_f64(*n as f64),
            SqlValue::Text(s) => JsValue::from_str(s),
        })
        .collect()
}

#[async_trait(?Send)]
impl Host for WorkerHost<'_> {
    async fn query(&self, sql: &str, params: &[SqlValue]) -> Result<Vec<Row>, HostError> {
        let stmt = self
            .db()?
            .prepare(sql)
            .bind(&js_params(params))
            .map_err(|e| d1_error("d1 bind", &e))?;
        let result = stmt.all().await.map_err(|e| d1_error("d1 query", &e))?;
        if let Some(err) = result.error() {
            return Err(fail(HostError::Storage, "d1 query", &err));
        }
        result.results::<Row>().map_err(|e| d1_error("d1 rows", &e))
    }

    async fn execute(&self, sql: &str, params: &[SqlValue]) -> Result<u64, HostError> {
        let stmt = self
            .db()?
            .prepare(sql)
            .bind(&js_params(params))
            .map_err(|e| d1_error("d1 bind", &e))?;
        let result = stmt.run().await.map_err(|e| d1_error("d1 run", &e))?;
        let changes = result
            .meta()
            .map_err(|e| d1_error("d1 meta", &e))?
            .and_then(|m| m.changes)
            .unwrap_or(0);
        Ok(u64::try_from(changes).unwrap_or(0))
    }

    async fn fetch(&self, req: &Outbound) -> Result<Inbound, HostError> {
        net::send(req)
            .await
            .inspect_err(|e| console_log!("fetch {}: {e:?}", req.url))
    }

    async fn fetch_cached(
        &self,
        url: &str,
        timeout_ms: u32,
        ttl_seconds: u32,
    ) -> Result<String, HostError> {
        let cache = Cache::default();
        if let Ok(Some(mut hit)) = cache.get(url, false).await
            && let Ok(text) = hit.text().await
        {
            return Ok(text);
        }
        let res = net::send(&Outbound::get(url, timeout_ms, 4 * 1024 * 1024)).await?;
        if !res.ok() || res.truncated {
            return Err(fail(HostError::Upstream, "upstream status", &res.status));
        }
        let text = String::from_utf8(res.body)
            .map_err(|e| fail(HostError::Upstream, "upstream body", &e))?;
        // Store a copy after responding; a cache failure only costs a refetch.
        let copy = ResponseBuilder::new()
            .with_header("content-type", "application/json")
            .and_then(|b| b.with_header("cache-control", &format!("public, max-age={ttl_seconds}")))
            .map(|b| b.fixed(text.clone().into_bytes()));
        if let Ok(copy) = copy {
            let key = url.to_owned();
            self.ctx.wait_until(async move {
                if let Err(e) = cache.put(key.as_str(), copy).await {
                    console_error!("cache put: {e}");
                }
            });
        }
        Ok(text)
    }

    fn fetch_in_background(&self, req: Outbound) {
        self.ctx.wait_until(async move {
            match net::send(&req).await {
                Ok(res) if res.ok() => {}
                Ok(res) => console_error!(
                    "background {} {}: status {}: {}",
                    req.method,
                    req.url,
                    res.status,
                    String::from_utf8_lossy(&res.body)
                ),
                Err(e) => console_error!("background {} {}: {e:?}", req.method, req.url),
            }
        });
    }

    async fn rate_limit(&self, key: &str) -> Result<bool, HostError> {
        self.limit(RATE_LIMIT_BINDING, key).await
    }

    async fn rate_limit_auth(&self, key: &str) -> Result<bool, HostError> {
        self.limit(AUTH_RATE_LIMIT_BINDING, key).await
    }

    fn now_ms(&self) -> i64 {
        // ms since 1970 fit in i64 exactly.
        #[allow(clippy::cast_possible_truncation)]
        let ms = js_sys::Date::now() as i64;
        ms
    }

    fn var(&self, name: &str) -> Option<String> {
        // A secret and a plain variable are both strings in the runtime.
        self.env
            .secret(name)
            .map(|s| s.to_string())
            .or_else(|_| self.env.var(name).map(|v| v.to_string()))
            .ok()
            .filter(|v| !v.is_empty())
    }

    fn log(&self, line: &str) {
        console_log!("{line}");
    }

    fn write_usage(&self, point: &DataPoint) {
        // No binding (a self-hosted copy without it): nothing to write.
        let Ok(dataset) = self.env.analytics_engine(USAGE_BINDING) else {
            return;
        };
        // writeDataPoint queues the point and returns at once; the runtime
        // sends it after the response. An error is logged, never raised.
        let built = AnalyticsEngineDataPointBuilder::new()
            .indexes([point.index])
            .blobs(point.blobs)
            .doubles(point.doubles)
            .write_to(&dataset);
        if let Err(e) = built {
            console_error!("usage data point: {e}");
        }
    }
}
