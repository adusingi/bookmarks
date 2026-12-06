//! A native [`Host`]: SQLite running the D1 migrations, canned upstream
//! answers, a fixed clock and plain variables.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

pub mod auth;
pub mod mcp;
pub mod oauth;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use async_trait::async_trait;
use bookmarks_worker::auth::{AccessScope, pat};
use bookmarks_worker::host::{Host, HostError, Inbound, Outbound, Row, SqlValue};
use bookmarks_worker::http::{Request, Response};
use bookmarks_worker::usage::DataPoint;
use rusqlite::types::{Value as Sql, ValueRef};
use rusqlite::{Connection, ErrorCode};
use serde_json::Value;

pub const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

pub fn read(path: &str) -> String {
    std::fs::read_to_string(format!("{ROOT}/{path}")).unwrap()
}

/// One canned upstream answer.
#[derive(Clone)]
pub enum Canned {
    Ok(u16, Vec<u8>),
    Fail(HostError),
}

pub struct TestHost {
    pub db: Connection,
    pub upstream: RefCell<HashMap<String, Canned>>,
    pub fetched: RefCell<Vec<Outbound>>,
    pub vars: RefCell<HashMap<String, String>>,
    pub allow: Cell<bool>,
    pub allow_auth: Cell<bool>,
    pub background: RefCell<Vec<Outbound>>,
    pub now: Cell<i64>,
    pub logs: RefCell<Vec<String>>,
    /// Usage data points written (Analytics Engine in the Worker).
    pub usage: RefCell<Vec<DataPoint>>,
    /// A write-scope personal access token made by `new`.
    pub token: String,
}

impl TestHost {
    /// Migrated, seeded, empty database; a write personal access token.
    pub fn new() -> Self {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        for file in [
            "0001_schema.sql",
            "0002_seed_categories.sql",
            "0003_auth.sql",
            "0004_agent_auth.sql",
        ] {
            db.execute_batch(&read(&format!("migrations/{file}")))
                .unwrap();
        }
        let host = Self {
            db,
            upstream: RefCell::default(),
            fetched: RefCell::default(),
            vars: RefCell::default(),
            allow: Cell::new(true),
            allow_auth: Cell::new(true),
            background: RefCell::default(),
            // 2026-12-06T01:02:03.456Z
            now: Cell::new(1_796_518_923_456),
            logs: RefCell::default(),
            usage: RefCell::default(),
            token: String::new(),
        };
        let token = host.make_pat(AccessScope::Write, None);
        Self { token, ..host }
    }

    /// The fixture database (fixtures/pg/dump.sql) imported like production.
    pub fn with_fixture_data() -> Self {
        let host = Self::new();
        let data = bookmarks_pg_to_d1::parse(&read("fixtures/pg/dump.sql")).unwrap();
        host.db
            .execute_batch(&bookmarks_pg_to_d1::to_sql(&data).unwrap())
            .unwrap();
        host
    }

    /// A new personal access token.
    pub fn make_pat(&self, scope: AccessScope, expires_at: Option<i64>) -> String {
        pollster::block_on(pat::create(self, "test", scope, expires_at)).unwrap()
    }

    pub fn set_var(&self, name: &str, value: &str) {
        self.vars.borrow_mut().insert(name.into(), value.into());
    }

    pub fn answer(&self, url: &str, status: u16, body: impl Into<Vec<u8>>) {
        self.upstream
            .borrow_mut()
            .insert(url.into(), Canned::Ok(status, body.into()));
    }

    pub fn fail(&self, url: &str, err: HostError) {
        self.upstream
            .borrow_mut()
            .insert(url.into(), Canned::Fail(err));
    }

    pub fn fetched_urls(&self) -> Vec<String> {
        self.fetched
            .borrow()
            .iter()
            .map(|o| o.url.clone())
            .collect()
    }

    fn get(&self, url: &str) -> Result<Inbound, HostError> {
        match self.upstream.borrow().get(url) {
            Some(Canned::Ok(status, body)) => Ok(Inbound {
                status: *status,
                body: body.clone(),
                truncated: false,
            }),
            Some(Canned::Fail(e)) => Err(*e),
            None => Err(HostError::Upstream),
        }
    }

    /// Send `req` through the router.
    pub fn send(&self, req: &Request) -> Response {
        pollster::block_on(bookmarks_worker::router::handle(self, req))
    }

    pub fn call(&self, method: &str, path: &str) -> Response {
        self.send(&request(method, path))
    }

    /// An owner-authenticated JSON write.
    pub fn write(&self, method: &str, path: &str, body: &Value) -> Response {
        let mut req =
            request(method, path).with_header("authorization", &format!("Bearer {}", self.token));
        req.body = serde_json::to_vec(body).unwrap();
        self.send(&req.with_header("content-type", "application/json"))
    }
}

pub fn request(method: &str, path: &str) -> Request {
    Request::new(
        method,
        format!("https://bookmarks.test{path}").parse().unwrap(),
    )
}

pub fn json(res: &Response) -> Value {
    serde_json::from_slice(&res.body)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&res.body)))
}

fn bind(params: &[SqlValue]) -> Vec<Sql> {
    params
        .iter()
        .map(|p| match p {
            SqlValue::Null => Sql::Null,
            SqlValue::Integer(n) => Sql::Integer(*n),
            SqlValue::Text(s) => Sql::Text(s.clone()),
        })
        .collect()
}

fn sql_error(e: &rusqlite::Error) -> HostError {
    match e.sqlite_error_code() {
        Some(ErrorCode::ConstraintViolation) => HostError::Constraint,
        _ => {
            eprintln!("sqlite: {e}");
            HostError::Storage
        }
    }
}

#[async_trait(?Send)]
impl Host for TestHost {
    async fn query(&self, sql: &str, params: &[SqlValue]) -> Result<Vec<Row>, HostError> {
        let mut stmt = self.db.prepare(sql).map_err(|e| sql_error(&e))?;
        let names: Vec<String> = stmt
            .column_names()
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let mut rows = stmt
            .query(rusqlite::params_from_iter(bind(params)))
            .map_err(|e| sql_error(&e))?;
        let mut out = Vec::new();
        while let Some(row) = rows.next().map_err(|e| sql_error(&e))? {
            let mut map = Row::new();
            for (i, name) in names.iter().enumerate() {
                let v = match row.get_ref(i).map_err(|e| sql_error(&e))? {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(n) => Value::from(n),
                    ValueRef::Real(f) => Value::from(f),
                    ValueRef::Text(t) => Value::from(String::from_utf8_lossy(t).into_owned()),
                    ValueRef::Blob(_) => return Err(HostError::Storage),
                };
                map.insert(name.clone(), v);
            }
            out.push(map);
        }
        Ok(out)
    }

    async fn execute(&self, sql: &str, params: &[SqlValue]) -> Result<u64, HostError> {
        self.db
            .execute(sql, rusqlite::params_from_iter(bind(params)))
            .map(|n| n as u64)
            .map_err(|e| sql_error(&e))
    }

    async fn fetch(&self, req: &Outbound) -> Result<Inbound, HostError> {
        self.fetched.borrow_mut().push(req.clone());
        let mut res = self.get(&req.url)?;
        if res.body.len() > req.max_bytes {
            res.body.truncate(req.max_bytes);
            res.truncated = true;
        }
        Ok(res)
    }

    async fn fetch_cached(
        &self,
        url: &str,
        timeout_ms: u32,
        _ttl: u32,
    ) -> Result<String, HostError> {
        self.fetched
            .borrow_mut()
            .push(Outbound::get(url, timeout_ms, usize::MAX));
        let res = self.get(url)?;
        if !res.ok() {
            return Err(HostError::Upstream);
        }
        String::from_utf8(res.body).map_err(|_| HostError::Upstream)
    }

    fn fetch_in_background(&self, req: Outbound) {
        self.background.borrow_mut().push(req);
    }

    async fn rate_limit(&self, _key: &str) -> Result<bool, HostError> {
        Ok(self.allow.get())
    }

    async fn rate_limit_auth(&self, _key: &str) -> Result<bool, HostError> {
        Ok(self.allow_auth.get())
    }

    fn now_ms(&self) -> i64 {
        self.now.get()
    }

    fn var(&self, name: &str) -> Option<String> {
        self.vars
            .borrow()
            .get(name)
            .filter(|v| !v.is_empty())
            .cloned()
    }

    fn log(&self, line: &str) {
        self.logs.borrow_mut().push(line.to_owned());
    }

    fn write_usage(&self, point: &DataPoint) {
        self.usage.borrow_mut().push(*point);
    }
}
