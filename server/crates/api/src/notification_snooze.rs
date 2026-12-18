//! "Remind me later" through the HTTP API (see
//! [`crate::notifications::snooze`]).

use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, IdPath, JsonBody, Problem},
    fields::Timestamp,
    notifications::snooze::{self, SnoozeError},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(snooze_notification))
}

#[derive(Debug, Deserialize, ToSchema)]
struct SnoozeRequest {
    /// When to be reminded again: 15 minutes to 30 days ahead, in whole
    /// seconds. Clients offer presets such as tomorrow morning or in three
    /// days, in the user's time zone.
    until: Timestamp,
    /// The token from a link in a delivered message (e.g. the email's
    /// "remind me later" link), instead of a session.
    #[serde(default)]
    token: Option<String>,
}

/// A notification put off until later.
#[derive(Debug, Serialize, ToSchema)]
pub struct SnoozedNotification {
    pub id: Uuid,
    /// Its kind, e.g. `service_due`.
    #[schema(example = "service_due")]
    pub kind: String,
    /// When it comes again, if it still applies then.
    pub snoozed_until: Timestamp,
}

/// Remind me later.
///
/// Puts a notification off until `until`. Nothing else changes: a due
/// service rule stays due. At that time the notification comes again on the
/// user's channels as a new notification with the current state (e.g. only
/// the rules still due, with their usage by then), or not at all if nothing
/// applies any more. Snoozing again before then moves the time. Works with
/// a session or with the `token` from a link in the delivered message.
#[utoipa::path(
    post,
    path = "/notifications/{id}/snooze",
    tag = "notifications",
    security((), ("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Notification id")),
    request_body = SnoozeRequest,
    responses(
        (status = 200, description = "Snoozed", body = SnoozedNotification),
        (status = 401, description = "Neither a valid session nor a valid `token`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`not_snoozable`: news such as a finished import cannot be put off; `already_resurfaced`: it came back already, snooze the new one", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_until`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn snooze_notification(
    State(state): State<AppState>,
    auth: Option<CurrentUser>,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<SnoozeRequest>,
) -> Result<Json<SnoozedNotification>, ApiError> {
    let user_id = match (auth, req.token.as_deref()) {
        (Some(auth), _) => auth.user_id,
        (None, Some(token)) if !token.is_empty() => snooze::link_token_user(&state.db, id, token)
            .await?
            .ok_or(ApiError::Unauthenticated)?,
        (None, _) => return Err(ApiError::Unauthenticated),
    };
    let mut tx = state.db.begin().await?;
    let now = OffsetDateTime::now_utc();
    let snoozed = snooze::snooze(&mut tx, &state.jobs, user_id, id, req.until.0, now)
        .await?
        .map_err(|err| match err {
            SnoozeError::NotFound => ApiError::not_found(),
            SnoozeError::NotSnoozable => ApiError::conflict("not_snoozable"),
            SnoozeError::AlreadyResurfaced => ApiError::conflict("already_resurfaced"),
            SnoozeError::InvalidUntil => ApiError::invalid("invalid_until"),
        })?;
    tx.commit().await?;
    Ok(Json(SnoozedNotification {
        id: snoozed.id,
        kind: snoozed.kind.as_str().to_owned(),
        snoozed_until: snoozed.until.into(),
    }))
}
