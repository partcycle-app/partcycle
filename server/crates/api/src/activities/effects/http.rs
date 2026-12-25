//! `/v1/activities/{id}/effects`.

use axum::{Json, extract::State};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::store::{self, ActivityEffects};
use crate::{
    AppState,
    activities::store as activities,
    auth::CurrentUser,
    error::{ApiError, IdPath, Problem},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(get_activity_effects))
}

/// What an activity did to the parts of its bike.
///
/// Every part that was mounted when it started, with what it counted and
/// its service rules before and after, all as of the activity.
#[utoipa::path(
    get,
    path = "/activities/{id}/effects",
    tag = "activities",
    params(("id" = Uuid, Path, description = "Activity id")),
    responses(
        (status = 200, description = "The effects", body = ActivityEffects),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_activity_effects(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<ActivityEffects>, ApiError> {
    let mut db = state.db.acquire().await?;
    let activity = activities::load(&mut db, auth.user_id, id).await?;
    Ok(Json(store::load(&mut db, &activity).await?))
}
