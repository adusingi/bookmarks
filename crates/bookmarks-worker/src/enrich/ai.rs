//! AI category pick (moved from `agent/parser.ts`), provider-agnostic:
//! Anthropic, OpenAI or none. Any failure gives `other`.
//!
//! Variables (Worker secrets or vars): `AI_PROVIDER` (`auto` | `anthropic` |
//! `openai` | `none`, default `auto`: Anthropic when `ANTHROPIC_API_KEY` is
//! set, else OpenAI when `OPENAI_API_KEY` is set, else none), `AI_MODEL`
//! (overrides the model), `CLAUDE_MODEL` (the bot's older Anthropic-only
//! override; `AI_MODEL` wins).

use bookmarks_core::{FALLBACK_CATEGORY, extract_category_slug};
use serde_json::{Value, json};

use crate::host::{Host, Outbound};

/// Default Anthropic model: the current Haiku (checked 2026-12-06; the bot
/// used `claude-haiku-4-5-20251001`).
pub const DEFAULT_ANTHROPIC_MODEL: &str = "claude-haiku-5-5";
/// Default OpenAI model (unchanged from the bot).
pub const DEFAULT_OPENAI_MODEL: &str = "gpt-4.1-mini";
/// Timeout of the AI call (same as the bot).
const AI_TIMEOUT_MS: u32 = 20_000;
const AI_MAX_BYTES: usize = 256 * 1024;

const SYSTEM_PROMPT: &str = "You are a resource categorisation assistant.
Given a URL, title, and description, pick the single best matching category slug from the list provided.
Respond ONLY with valid JSON: {\"slug\": \"<slug>\"}
If nothing fits well, use \"other\".";

/// The outcome of a pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    /// The chosen slug (one of the given slugs, or `other`).
    pub slug: String,
    /// `ai` when a provider answered with a known slug, else `fallback`.
    pub source: &'static str,
    /// Why the fallback was used, when it was.
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Provider {
    Anthropic,
    OpenAi,
    None,
}

fn provider(host: &dyn Host) -> Provider {
    let configured = host
        .var("AI_PROVIDER")
        .map(|p| p.trim().to_ascii_lowercase());
    match configured.as_deref() {
        Some("anthropic") => Provider::Anthropic,
        Some("openai") => Provider::OpenAi,
        Some("none") => Provider::None,
        _ if host.var("ANTHROPIC_API_KEY").is_some() => Provider::Anthropic,
        _ if host.var("OPENAI_API_KEY").is_some() => Provider::OpenAi,
        _ => Provider::None,
    }
}

fn model(host: &dyn Host, provider: Provider) -> String {
    let set = |name: &str| {
        host.var(name)
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    if let Some(m) = set("AI_MODEL") {
        return m;
    }
    match provider {
        Provider::Anthropic => {
            set("CLAUDE_MODEL").unwrap_or_else(|| DEFAULT_ANTHROPIC_MODEL.to_owned())
        }
        Provider::OpenAi | Provider::None => DEFAULT_OPENAI_MODEL.to_owned(),
    }
}

fn user_message(url: &str, title: &str, description: Option<&str>, slugs: &[String]) -> String {
    let listed = serde_json::to_string(slugs).unwrap_or_else(|_| "[]".to_owned());
    let description = description.filter(|d| !d.is_empty()).unwrap_or("N/A");
    format!(
        "URL: {url}\nTitle: {title}\nDescription: {description}\n\nAvailable category slugs: {listed}"
    )
}

/// The request for `provider`, or `None` when its key is missing.
fn request(host: &dyn Host, provider: Provider, message: &str) -> Option<Outbound> {
    let model = model(host, provider);
    let (url, key_header, body) = match provider {
        Provider::Anthropic => {
            let key = host.var("ANTHROPIC_API_KEY")?;
            let mut body = json!({
                "model": model,
                "max_tokens": 256,
                "system": SYSTEM_PROMPT,
                "messages": [{ "role": "user", "content": message }],
            });
            // Haiku models accept thinking off; a one-word classification
            // does not need it. Other models keep their defaults.
            if model.starts_with("claude-haiku-") {
                body["thinking"] = json!({ "type": "disabled" });
            }
            (
                "https://api.anthropic.com/v1/messages",
                ("x-api-key", key),
                body,
            )
        }
        Provider::OpenAi => {
            let key = host.var("OPENAI_API_KEY")?;
            let body = json!({
                "model": model,
                "temperature": 0,
                "messages": [
                    { "role": "system", "content": SYSTEM_PROMPT },
                    { "role": "user", "content": message },
                ],
            });
            (
                "https://api.openai.com/v1/chat/completions",
                ("authorization", format!("Bearer {key}")),
                body,
            )
        }
        Provider::None => return None,
    };
    let mut req = Outbound::get(url, AI_TIMEOUT_MS, AI_MAX_BYTES)
        .header("content-type", "application/json")
        .header(key_header.0, key_header.1);
    if provider == Provider::Anthropic {
        req = req.header("anthropic-version", "2023-06-01");
    }
    req.method = "POST";
    req.body = Some(body.to_string());
    Some(req)
}

/// The reply text: Anthropic's first text block, or OpenAI's first message.
fn reply_text(provider: Provider, body: &Value) -> Option<String> {
    let text = match provider {
        Provider::Anthropic => body["content"]
            .as_array()?
            .iter()
            .find(|b| b["type"] == "text")?["text"]
            .as_str()?,
        Provider::OpenAi => body["choices"][0]["message"]["content"].as_str()?,
        Provider::None => return None,
    };
    Some(text.trim().to_owned())
}

fn fallback(note: impl Into<String>) -> Pick {
    Pick {
        slug: FALLBACK_CATEGORY.to_owned(),
        source: "fallback",
        note: Some(note.into()),
    }
}

/// Pick a category slug for a link from `slugs`.
pub async fn pick_category(
    host: &dyn Host,
    url: &str,
    title: &str,
    description: Option<&str>,
    slugs: &[String],
) -> Pick {
    let provider = provider(host);
    let message = user_message(url, title, description, slugs);
    let Some(req) = request(host, provider, &message) else {
        return fallback("No AI provider is configured; the category is `other`.");
    };
    let res = match host.fetch(&req).await {
        Ok(res) if res.ok() => res,
        Ok(res) => {
            host.log(&format!("AI category pick: HTTP {}", res.status));
            return fallback("The AI provider failed; the category is `other`.");
        }
        Err(_) => return fallback("The AI provider did not answer; the category is `other`."),
    };
    let body: Value = serde_json::from_slice(&res.body).unwrap_or(Value::Null);
    let raw = reply_text(provider, &body).unwrap_or_default();
    let slug = extract_category_slug(&raw, slugs);
    if slug == FALLBACK_CATEGORY && !raw.contains("\"other\"") {
        return fallback("The AI reply named no known category; the category is `other`.");
    }
    Pick {
        slug,
        source: "ai",
        note: None,
    }
}
