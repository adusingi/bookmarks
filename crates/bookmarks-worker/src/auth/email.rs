//! The sign-in email over the ZeptoMail HTTP API (never SMTP). The pattern
//! is `academy-mobayilo/lib/email-transport.ts`: one JSON `POST` with the
//! `Zoho-enczapikey` token, from the verified `noreply@mobayilo.com`.

use serde_json::json;

use crate::host::{Host, Outbound};

/// The ZeptoMail send endpoint.
pub const ZEPTOMAIL_URL: &str = "https://api.zeptomail.com/v1.1/email";
/// The sender address (verified in the shared ZeptoMail account).
pub const FROM_ADDRESS: &str = "noreply@mobayilo.com";
/// The sender name.
const FROM_NAME: &str = "Bookmarks";
/// Timeout of the send.
const TIMEOUT_MS: u32 = 10_000;

/// The ZeptoMail request for a magic-link email to `to`.
#[must_use]
pub fn magic_link_request(token: &str, to: &str, link: &str) -> Outbound {
    let text = format!(
        "Sign in to Bookmarks with this link:\n\n{link}\n\n\
         The link works once and expires in 15 minutes. \
         If you did not ask for it, ignore this email.\n"
    );
    let html = format!(
        "<p>Sign in to Bookmarks with this link:</p>\
         <p><a href=\"{link}\">Sign in to Bookmarks</a></p>\
         <p>The link works once and expires in 15 minutes. \
         If you did not ask for it, ignore this email.</p>",
        link = escape(link)
    );
    let payload = json!({
        "from": { "address": FROM_ADDRESS, "name": FROM_NAME },
        "to": [{ "email_address": { "address": to } }],
        "subject": "Sign in to Bookmarks",
        "htmlbody": html,
        "textbody": text,
    });
    Outbound::post(ZEPTOMAIL_URL, payload.to_string(), TIMEOUT_MS, 16 * 1024)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .header("authorization", format!("Zoho-enczapikey {token}"))
}

/// Send the magic link: in the background over ZeptoMail when a token is
/// set, else (development) write the link to the Worker log.
pub fn send_magic_link(host: &dyn Host, zepto_token: Option<&str>, to: &str, link: &str) {
    match zepto_token {
        Some(token) => host.fetch_in_background(magic_link_request(token, to, link)),
        None => host.log(&format!(
            "No email provider (ZEPTOMAIL_SEND_MAIL_TOKEN unset): magic link for the owner: {link}"
        )),
    }
}

/// HTML-escape an attribute value.
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
