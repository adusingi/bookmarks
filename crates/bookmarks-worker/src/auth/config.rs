//! Which sign-in methods this install offers, read from Worker variables.

use crate::host::Host;

/// The owner's email address (magic link and Google).
pub const OWNER_EMAIL: &str = "OWNER_EMAIL";
/// The ZeptoMail "Send Mail" token: the email provider.
pub const ZEPTOMAIL_TOKEN: &str = "ZEPTOMAIL_SEND_MAIL_TOKEN";
/// Google OAuth client id.
pub const GOOGLE_CLIENT_ID: &str = "GOOGLE_CLIENT_ID";
/// Google OAuth client secret.
pub const GOOGLE_CLIENT_SECRET: &str = "GOOGLE_CLIENT_SECRET";
/// The fallback password, used only when no email provider is set.
pub const ADMIN_PASSWORD: &str = "ADMIN_PASSWORD";

/// Shortest accepted `ADMIN_PASSWORD`; a shorter one turns password sign-in off.
pub const MIN_PASSWORD_LEN: usize = 12;

/// The sign-in settings of one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthConfig {
    /// `OWNER_EMAIL`, trimmed and lower case.
    pub owner_email: Option<String>,
    /// The ZeptoMail token without a `Zoho-enczapikey ` prefix.
    pub zepto_token: Option<String>,
    /// Google client id and secret, when both are set.
    pub google: Option<(String, String)>,
    /// `ADMIN_PASSWORD`, when it is long enough and no email provider is set.
    pub password: Option<String>,
}

impl AuthConfig {
    /// Read the settings.
    #[must_use]
    pub fn from_host(host: &dyn Host) -> Self {
        let trimmed = |name: &str| {
            host.var(name)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        let zepto_token = trimmed(ZEPTOMAIL_TOKEN).map(|t| {
            let bare = t
                .get(..16)
                .filter(|p| p.eq_ignore_ascii_case("zoho-enczapikey "))
                .map_or(t.as_str(), |_| &t[16..]);
            bare.trim().to_owned()
        });
        let google = trimmed(GOOGLE_CLIENT_ID).zip(trimmed(GOOGLE_CLIENT_SECRET));
        let password = if zepto_token.is_some() {
            None
        } else {
            // Not trimmed: the password is what the owner set.
            host.var(ADMIN_PASSWORD)
                .filter(|p| p.chars().count() >= MIN_PASSWORD_LEN)
        };
        Self {
            owner_email: trimmed(OWNER_EMAIL).map(|e| e.to_lowercase()),
            zepto_token,
            google,
            password,
        }
    }

    /// True when `email` is the owner's address (case and spaces ignored).
    #[must_use]
    pub fn is_owner_email(&self, email: &str) -> bool {
        self.owner_email
            .as_deref()
            .is_some_and(|owner| owner == email.trim().to_lowercase())
    }
}
