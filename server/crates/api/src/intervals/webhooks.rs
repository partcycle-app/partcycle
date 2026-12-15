//! Webhooks from Intervals.icu: a ride was uploaded, analysed or changed.
//!
//! Intervals posts `{"secret": "...", "events": [{"athlete_id", "type",
//! "timestamp", ...}]}` to the URL set on our app's page there, and retries
//! with backoff until it gets a 2xx. We check the secret, then queue an
//! incremental sync for each athlete named in an activity event: the sync
//! reads the last days anyway, so the event's details do not matter, and
//! bursts of events (upload, then analysis a minute later) fold into few
//! syncs through the job's uniqueness.

use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use utoipa::ToSchema;
use uuid::Uuid;

use super::sync;
use crate::{AppState, error::ApiError, error::Problem};

#[derive(Debug, Deserialize, ToSchema)]
pub(super) struct WebhookPayload {
    /// The secret from our app's page at Intervals.
    secret: String,
    #[serde(default)]
    events: Vec<WebhookEvent>,
}

#[derive(Debug, Deserialize, ToSchema)]
struct WebhookEvent {
    #[schema(example = "i12345")]
    athlete_id: String,
    /// E.g. `ACTIVITY_UPLOADED`, `ACTIVITY_ANALYZED`, `ACTIVITY_UPDATED`.
    /// Events that are not about activities are ignored.
    #[serde(rename = "type")]
    kind: String,
}

/// Receive webhook events from Intervals.icu.
///
/// Not for clients: Intervals calls it. Authenticated by the shared secret
/// in the body.
#[utoipa::path(
    post,
    path = "/intervals-webhooks",
    tag = "intervals",
    security(()),
    request_body = WebhookPayload,
    responses(
        (status = 204, description = "Received"),
        (status = 403, description = "`invalid_webhook_secret`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "`not_found`: webhooks are not configured on this server", body = Problem, content_type = "application/problem+json"),
    ),
)]
pub(super) async fn receive_webhook(
    State(state): State<AppState>,
    crate::error::JsonBody(payload): crate::error::JsonBody<WebhookPayload>,
) -> Result<StatusCode, ApiError> {
    let Some(expected) = &state.intervals.webhook_secret else {
        return Err(ApiError::not_found());
    };
    if !same_secret(&payload.secret, expected) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "invalid_webhook_secret",
        ));
    }
    let mut athletes: Vec<&str> = payload
        .events
        .iter()
        .filter(|e| e.kind.starts_with("ACTIVITY_"))
        .map(|e| e.athlete_id.as_str())
        .collect();
    athletes.sort_unstable();
    athletes.dedup();
    if athletes.is_empty() {
        return Ok(StatusCode::NO_CONTENT);
    }
    let users: Vec<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM intervals_connection
         WHERE athlete_id = ANY ($1) AND status = 'active' AND sync_error IS NULL",
    )
    .bind(&athletes)
    .fetch_all(&state.db)
    .await?;
    for user_id in users {
        state
            .jobs
            .insert(sync::IntervalsSync {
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
fn same_secret(given: &str, expected: &str) -> bool {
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
