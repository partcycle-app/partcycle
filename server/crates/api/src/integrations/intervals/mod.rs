//! Intervals.icu, the first provider: it collects rides straight from
//! Garmin, Wahoo, COROS and others, and we read them from there.
//!
//! Linking itself is shared (see [`crate::integrations`]); this module only
//! knows how to talk to Intervals.

pub mod client;

use super::{Account, Grant, Service, UpstreamError};
use client::{Client, Credentials, OAuthApp};

pub const DEFAULT_BASE_URL: &str = "https://intervals.icu";

/// What the server knows to talk to Intervals.icu.
#[derive(Debug, Clone)]
pub struct Intervals {
    pub client: Client,
    /// Our registered OAuth app; `None`: OAuth linking is off.
    pub oauth: Option<OAuthApp>,
    /// Whether users may link with a personal API key (self-hosting).
    pub allow_api_key: bool,
}

impl Intervals {
    /// Linking switched off (no OAuth app, no API keys).
    pub fn disabled() -> Self {
        Self {
            client: Client::new(DEFAULT_BASE_URL.parse().expect("valid URL"))
                .expect("HTTP client builds"),
            oauth: None,
            allow_api_key: false,
        }
    }
}

impl From<client::Athlete> for Account {
    fn from(a: client::Athlete) -> Self {
        Self {
            id: a.id,
            name: a.name,
        }
    }
}

impl Service for Intervals {
    fn oauth_enabled(&self) -> bool {
        self.oauth.is_some()
    }

    fn api_key_allowed(&self) -> bool {
        self.allow_api_key
    }

    fn authorize_url(&self, state: &str, code_challenge: &str) -> Option<String> {
        let app = self.oauth.as_ref()?;
        Some(self.client.authorize_url(app, state, code_challenge).into())
    }

    async fn exchange_code(&self, code: &str, verifier: &str) -> Result<Grant, UpstreamError> {
        let app = self
            .oauth
            .as_ref()
            .ok_or_else(|| UpstreamError::Other(anyhow::anyhow!("OAuth is off")))?;
        let token = self.client.exchange_code(app, code, verifier).await?;
        Ok(Grant {
            access_token: token.access_token,
            scope: token.scope,
            account: token.athlete.into(),
        })
    }

    async fn check_api_key(&self, key: &str) -> Result<Account, UpstreamError> {
        // Athlete id 0 is "whoever the key belongs to".
        let athlete = self
            .client
            .athlete(&Credentials::ApiKey(key.to_owned()), "0")
            .await?;
        Ok(athlete.into())
    }

    async fn revoke(&self, token: &str) -> Result<(), UpstreamError> {
        self.client.disconnect(token).await
    }
}
