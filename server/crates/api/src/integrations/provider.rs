//! What a provider implements ([`Service`]) and the types it speaks.

use std::future::Future;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::Date;
use utoipa::ToSchema;

use crate::{activities::store::NewActivity, error::ApiError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Method {
    /// Through our OAuth app.
    Oauth,
    /// With the user's personal API key.
    ApiKey,
}

/// How we authenticate at a provider.
#[derive(Clone)]
pub enum Credentials {
    /// Access token from the OAuth flow (`Authorization: Bearer`).
    Token(String),
    /// The user's personal API key.
    ApiKey(String),
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Token(_) => "Token(..)",
            Self::ApiKey(_) => "ApiKey(..)",
        })
    }
}

/// A failed call to a provider.
#[derive(Debug)]
pub enum UpstreamError {
    /// 401/403: the token or key no longer works (revoked, deleted app).
    Unauthorized,
    /// 404 for the account or a resource.
    NotFound,
    /// 429: retry after this many seconds.
    RateLimited(u64),
    /// Anything else: network trouble, 5xx, a body we can't read.
    Other(anyhow::Error),
}

impl std::fmt::Display for UpstreamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unauthorized => f.write_str("the provider rejected the credentials"),
            Self::NotFound => f.write_str("not found at the provider"),
            Self::RateLimited(s) => write!(f, "rate limited by the provider, retry in {s} s"),
            Self::Other(err) => write!(f, "request to the provider failed: {err:#}"),
        }
    }
}

impl std::error::Error for UpstreamError {}

impl From<reqwest::Error> for UpstreamError {
    fn from(err: reqwest::Error) -> Self {
        Self::Other(err.into())
    }
}

/// The account behind a token or key.
#[derive(Debug, Clone)]
pub struct Account {
    pub id: String,
    pub name: Option<String>,
}

/// What an OAuth code was traded for.
// No `Debug`: it holds a secret.
#[derive(Clone)]
pub struct Grant {
    pub access_token: String,
    pub scope: Option<String>,
    pub account: Account,
}

/// What a provider implements for linking.
pub trait Service: Sync {
    /// Whether our OAuth app for it is configured.
    fn oauth_enabled(&self) -> bool;
    /// Whether users may link with a personal API key (self-hosting).
    fn api_key_allowed(&self) -> bool;
    /// Where to send the user; `None` if OAuth is off.
    fn authorize_url(&self, state: &str, code_challenge: &str) -> Option<String>;
    /// Trades the redirect's code for a token.
    fn exchange_code(
        &self,
        code: &str,
        verifier: &str,
    ) -> impl Future<Output = Result<Grant, UpstreamError>> + Send;
    /// The account a personal API key belongs to.
    fn check_api_key(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Account, UpstreamError>> + Send;
    /// Revokes our app's access for the token's account.
    fn revoke(&self, token: &str) -> impl Future<Output = Result<(), UpstreamError>> + Send;
    /// The account's bikes (not shoes, not components).
    fn gear(
        &self,
        linked: &Linked,
    ) -> impl Future<Output = Result<Vec<RemoteBike>, UpstreamError>> + Send;
    /// The account's activities from `from` (a UTC day; everything if
    /// `None`) until now.
    fn activities(
        &self,
        linked: &Linked,
        from: Option<Date>,
    ) -> impl Future<Output = Result<Vec<Remote>, UpstreamError>> + Send;
    /// The accounts a webhook call asks to sync. `404 not_found` if the
    /// provider's webhooks are off here, `403 invalid_webhook_secret` if the
    /// call is not from the provider (check with [`same_secret`]).
    fn webhook_accounts(&self, body: &serde_json::Value) -> Result<Vec<String>, ApiError>;
}

/// A user's stored credentials, opened.
#[derive(Debug, Clone)]
pub struct Linked {
    pub account_id: String,
    pub method: Method,
    pub credentials: Credentials,
}

/// A bike as the provider knows it, stored for the mapping screen.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteBike {
    pub id: String,
    pub name: Option<String>,
    pub retired: bool,
    /// Metres, as the provider counts them.
    pub distance: Option<f64>,
}

/// One entry of the provider's activity list, read for us.
#[derive(Debug, Clone)]
pub enum Remote {
    /// A ride: `bike_id` empty, `source`, `external_id` and
    /// `source_gear_id` set. Checked with [`NewActivity::validated`] here.
    Ride(NewActivity),
    /// The provider has it but may not pass it on (Intervals: rides it got
    /// from Strava).
    Withheld {
        id: String,
        /// Where the provider got it, e.g. `STRAVA`.
        origin: Option<String>,
        started_on: Option<Date>,
    },
    /// Another sport.
    NotRide,
    /// Missing or impossible values.
    Invalid,
}

/// Compares secrets in constant time (by their hashes, so the length does
/// not leak either).
pub fn same_secret(given: &str, expected: &str) -> bool {
    let (a, b) = (Sha256::digest(given), Sha256::digest(expected));
    a.iter()
        .zip(b.iter())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

#[cfg(test)]
mod tests {
    #[test]
    fn secrets_compare() {
        assert!(super::same_secret("abc", "abc"));
        assert!(!super::same_secret("abc", "abd"));
        assert!(!super::same_secret("", "abc"));
    }
}
