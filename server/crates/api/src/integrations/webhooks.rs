//! Webhooks from providers: a ride was uploaded, analysed or changed.
//!
//! The provider posts to `/v1/webhooks/{provider}` and retries until it gets
//! a 2xx. Its [`Service`](super::Service) checks the call and names the
//! accounts; we queue an incremental sync for each active link among them.
//! The sync reads the last days anyway, so the event's details do not
//! matter, and bursts of events (upload, then analysis a minute later) fold
//! into few syncs through the job's uniqueness.

use axum::{extract::State, http::StatusCode};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{Provider, ProviderPath, Service, sync::IntegrationSync};
use crate::{
    AppState,
    error::{ApiError, JsonBody, Problem},
};

/// Receive webhook events from a provider.
///
/// Not for clients: the provider calls it, authenticated by its shared
/// secret. Intervals.icu sends `{"secret", "events": [{"athlete_id",
/// "type"}]}`; events whose type does not start with `ACTIVITY_` are ignored.
#[utoipa::path(
    post,
    path = "/webhooks/{provider}",
    tag = "integrations",
    security(()),
    params(("provider" = Provider, Path, description = "The provider")),
    request_body(content = serde_json::Value, description = "The provider's payload"),
    responses(
        (status = 204, description = "Received"),
        (status = 403, description = "`invalid_webhook_secret`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "`not_found`: unknown provider, or its webhooks are not configured on this server", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_body`", body = Problem, content_type = "application/problem+json"),
    ),
)]
pub(super) async fn receive_webhook(
    State(state): State<AppState>,
    ProviderPath(provider): ProviderPath,
    JsonBody(body): JsonBody<serde_json::Value>,
) -> Result<StatusCode, ApiError> {
    let mut accounts = match provider {
        Provider::Intervals => state.integrations.intervals.webhook_accounts(&body)?,
    };
    accounts.sort_unstable();
    accounts.dedup();
    if accounts.is_empty() {
        return Ok(StatusCode::NO_CONTENT);
    }
    let users: Vec<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM integration
         WHERE provider = $1 AND account_id = ANY ($2)
           AND status = 'active' AND sync_error IS NULL",
    )
    .bind(provider.as_str())
    .bind(&accounts)
    .fetch_all(&state.db)
    .await?;
    for user_id in users {
        state
            .jobs
            .insert(IntegrationSync {
                provider,
                user_id,
                full: false,
            })
            .await
            .map_err(|err| ApiError::Internal(anyhow::anyhow!(err)))?;
    }
    Ok(StatusCode::NO_CONTENT)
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
