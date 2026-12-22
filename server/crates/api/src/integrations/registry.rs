//! The providers this server can talk to.

use domain::activity::Provider;

use super::{
    intervals::Intervals,
    provider::{Method, Service},
};
use crate::{crypto::Cipher, error::ApiError};

/// What the server knows to talk to the providers.
#[derive(Debug, Clone)]
pub struct Integrations {
    /// Seals tokens and keys. Without it, linking is off altogether.
    pub cipher: Option<Cipher>,
    pub intervals: Intervals,
}

impl Integrations {
    /// Linking switched off (no key, no OAuth apps).
    pub fn disabled() -> Self {
        Self {
            cipher: None,
            intervals: Intervals::disabled(),
        }
    }

    pub(super) fn cipher(&self) -> Result<&Cipher, ApiError> {
        self.cipher
            .as_ref()
            .ok_or(ApiError::not_configured("integrations_not_configured"))
    }

    /// The ways users can link `provider` on this server; empty: not at all.
    pub(super) fn methods(&self, provider: Provider) -> Vec<Method> {
        if self.cipher.is_none() {
            return Vec::new();
        }
        let service = match provider {
            Provider::Intervals => &self.intervals,
        };
        [
            (Method::Oauth, service.oauth_enabled()),
            (Method::ApiKey, service.api_key_allowed()),
        ]
        .into_iter()
        .filter_map(|(m, on)| on.then_some(m))
        .collect()
    }
}
