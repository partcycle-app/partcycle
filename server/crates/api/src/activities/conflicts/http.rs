//! `/v1/activity-conflicts`.

use axum::{Json, extract::State, http::StatusCode};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::store::{self, ActivityConflict};
use crate::{
    AppState,
    activities::store::Activity,
    auth::CurrentUser,
    error::{ApiError, IdPath, Problem, QueryParams},
    pagination::{Page, PageParams, parse_id},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_conflicts))
        .routes(routes!(count_conflicts))
        .routes(routes!(get_conflict, drop_conflict))
        .routes(routes!(accept_conflict))
}

/// List the conflicts to resolve, oldest first.
#[utoipa::path(
    get,
    path = "/activity-conflicts",
    tag = "activities",
    params(PageParams),
    responses(
        (status = 200, description = "Conflicts, oldest first", body = Page<ActivityConflict>),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_conflicts(
    State(state): State<AppState>,
    auth: CurrentUser,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<ActivityConflict>>, ApiError> {
    let limit = page.limit()?;
    let after = parse_id(&page)?;
    let mut db = state.db.acquire().await?;
    let items = store::list(&mut db, auth.user_id, after, i64::from(limit) + 1).await?;
    Ok(Json(Page::new(items, limit, |c| c.id.to_string())))
}

/// The number of conflicts to resolve.
#[derive(Debug, Serialize, ToSchema)]
pub struct ActivityConflictCount {
    pub count: i64,
}

/// Count the conflicts to resolve.
#[utoipa::path(
    get,
    path = "/activity-conflicts/count",
    tag = "activities",
    responses(
        (status = 200, description = "How many there are", body = ActivityConflictCount),
    ),
)]
async fn count_conflicts(
    State(state): State<AppState>,
    auth: CurrentUser,
) -> Result<Json<ActivityConflictCount>, ApiError> {
    let mut db = state.db.acquire().await?;
    let count = store::count(&mut db, auth.user_id).await?;
    Ok(Json(ActivityConflictCount { count }))
}

/// Get a conflict with the activities it overlaps.
#[utoipa::path(
    get,
    path = "/activity-conflicts/{id}",
    tag = "activities",
    params(("id" = Uuid, Path, description = "Conflict id")),
    responses(
        (status = 200, description = "The conflict", body = ActivityConflict),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_conflict(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<ActivityConflict>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(store::load(&mut db, auth.user_id, id).await?))
}

/// Keep the incoming ride.
///
/// Deletes the activities it overlaps and stores it as an activity.
#[utoipa::path(
    post,
    path = "/activity-conflicts/{id}/accept",
    tag = "activities",
    params(("id" = Uuid, Path, description = "Conflict id")),
    responses(
        (status = 201, description = "Stored; the conflict is gone", body = Activity),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn accept_conflict(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<(StatusCode, Json<Activity>), ApiError> {
    let mut tx = state.db.begin().await?;
    let activity = store::accept(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(activity)))
}

/// Keep the existing activities and drop the incoming ride.
#[utoipa::path(
    delete,
    path = "/activity-conflicts/{id}",
    tag = "activities",
    params(("id" = Uuid, Path, description = "Conflict id")),
    responses(
        (status = 204, description = "Dropped"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn drop_conflict(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    store::discard(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
