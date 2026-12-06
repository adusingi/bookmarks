//! The Cloudflare Worker of Bookmarks (tickets 02 to 09).
//!
//! - `/api/v1`: the REST view of the tool registry ([`api`],
//!   [`bookmarks_tools`]), run by [`backend`] over D1 ([`store`]), with
//!   enrichment on save ([`enrich`]) and the OKF export ([`okf`]).
//! - The old `/api/*` routes with the same JSON as the Next.js app ([`legacy`]).
//! - Owner sign-in and sessions, and owner auth for write tools ([`auth`]);
//!   the rate limit on both APIs.
//! - The HTML pages ([`pages`], tickets 03, 04 and 09).
//! - Usage metrics ([`usage`]) and the MCP Registry proof ([`registry`]),
//!   ticket 09.
//!
//! Everything except `glue` is plain Rust over the [`host::Host`] trait and
//! is tested natively with `cargo test` (SQLite runs the D1 migrations and
//! SQL). `glue` (wasm32 only) adapts the Workers runtime to it.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod agents;
pub mod api;
pub mod auth;
pub mod backend;
pub mod enrich;
pub mod host;
pub mod http;
pub mod legacy;
pub mod mcp;
pub mod okf;
pub mod pages;
pub mod registry;
pub mod router;
pub mod store;
pub mod usage;
pub mod zip;

#[cfg(target_arch = "wasm32")]
mod glue;
