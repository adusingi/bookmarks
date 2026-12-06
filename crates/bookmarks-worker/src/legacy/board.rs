//! `GET /api/resources` and `GET /api/categories`, byte-identical to the old
//! Next.js routes for the same data (decision D6). Times are written as
//! JavaScript wrote them (`toISOString`, milliseconds).

use bookmarks_core::{Bookmark, Category, to_js_iso};
use serde::Serialize;

use super::js::{self, JsNumber};
use crate::host::Host;
use crate::http::{Request, Response};
use crate::store::bookmarks::{self, Filter};
use crate::store::categories;

#[derive(Serialize)]
struct OldError<'a> {
    success: bool,
    error: &'a str,
}

#[derive(Serialize)]
struct List<T> {
    success: bool,
    data: T,
}

/// The old `{ success: false, error: "…" }` shape (a string, not an object).
#[must_use]
pub fn old_error(status: u16, message: &str) -> Response {
    let body = OldError {
        success: false,
        error: message,
    };
    Response::json(status, &body)
}

#[derive(Serialize)]
struct Page<'a> {
    success: bool,
    data: &'a [Bookmark],
    meta: Meta,
}

#[derive(Serialize)]
struct Meta {
    limit: JsNumber,
    offset: JsNumber,
}

/// `limit` as `Math.min(Number(limit ?? "50"), 200)`; `offset` as
/// `Number(offset ?? "0")`. Postgres rejected what is not a whole number
/// `>= 0` (a 500); here that is a 400 in the old error shape.
fn paging(req: &Request) -> Result<(u32, u32), Response> {
    // JS `Math.min(NaN, 200)` is NaN; Rust's `f64::min` would give 200.
    let limit = js::number(&req.query("limit").unwrap_or_else(|| "50".to_owned()));
    let limit = if limit.is_nan() {
        limit
    } else {
        limit.min(200.0)
    };
    let offset = js::number(&req.query("offset").unwrap_or_else(|| "0".to_owned()));
    let whole = |v: f64| v.is_finite() && v >= 0.0 && v.fract() == 0.0 && v <= f64::from(u32::MAX);
    if !whole(limit) || !whole(offset) {
        return Err(old_error(400, "Invalid limit or offset"));
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Ok((limit as u32, offset as u32))
}

/// `GET /api/resources?category=&q=&limit=&offset=`. A non-empty `q` wins
/// over `category`, as before.
pub async fn resources(host: &dyn Host, req: &Request) -> Response {
    let (limit, offset) = match paging(req) {
        Ok(p) => p,
        Err(res) => return res,
    };
    let q = req.query("q").filter(|q| !q.is_empty());
    let category = req.query("category").filter(|c| !c.is_empty());
    let filter = match &q {
        Some(q) => Filter {
            category: None,
            text: Some(q),
        },
        None => Filter {
            category: category.as_deref(),
            text: None,
        },
    };
    let rows = match bookmarks::list(host, &filter, limit, offset).await {
        Ok(rows) => rows,
        Err(_) => return old_error(500, "Internal error"),
    };
    let data: Vec<Bookmark> = rows
        .into_iter()
        .map(|b| Bookmark {
            created_at: to_js_iso(&b.created_at),
            ..b
        })
        .collect();
    let page = Page {
        success: true,
        data: &data,
        meta: Meta {
            limit: JsNumber(f64::from(limit)),
            offset: JsNumber(f64::from(offset)),
        },
    };
    Response::json(200, &page)
}

/// `GET /api/categories`: every category by name.
pub async fn categories(host: &dyn Host) -> Response {
    let rows = match categories::list(host).await {
        Ok(rows) => rows,
        Err(_) => return old_error(500, "Internal error"),
    };
    let data: Vec<Category> = rows
        .into_iter()
        .map(|c| Category {
            created_at: to_js_iso(&c.created_at),
            ..c
        })
        .collect();
    let body = List {
        success: true,
        data,
    };
    Response::json(200, &body)
}
