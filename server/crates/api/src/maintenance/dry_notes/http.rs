//! `/v1/service-rules/{id}/dry-notes`.

use axum::{Json, extract::State, http::StatusCode};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::store;
use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, IdPath, Problem},
    maintenance::rules::store::ServiceRule,
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(create_dry_note))
        .routes(routes!(delete_dry_note))
}

/// Note that the chain sounds dry.
///
/// Only for rules of the kind `wax`. The rule is due from now on, whatever
/// its interval says, until the next waxing; `status.noted_dry` says since
/// when and after how much riding. The interval stays as it is. No reminder
/// is sent for it: the user knows.
#[utoipa::path(
    post,
    path = "/service-rules/{id}/dry-notes",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Rule id")),
    responses(
        (status = 201, description = "Noted; the rule's new state", body = ServiceRule),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`already_noted`: in this cycle; `rule_not_started`: the rule's `starts_at` lies ahead", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`kind_not_allowed`: not a waxing rule", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_dry_note(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<(StatusCode, Json<ServiceRule>), ApiError> {
    let mut tx = state.db.begin().await?;
    let rule = store::create(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(rule)))
}

/// Delete a dry note, e.g. one made by mistake.
///
/// The rule is due by its interval again.
#[utoipa::path(
    delete,
    path = "/dry-notes/{id}",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Note id, from `status.noted_dry`")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_dry_note(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    store::delete(&state.db, auth.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
