//! `/v1/activities`.

use axum::{Json, extract::State, http::StatusCode};
use domain::{
    activity::{ActivityType, Source},
    timestamp::Timestamp,
};
use serde::Deserialize;
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use super::store::{self, Activity, ActivityFilter, NewActivity, Point};
use crate::{
    AppState,
    auth::CurrentUser,
    bikes::store as bikes,
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
    fields::nullable,
    pagination::{Page, PageParams},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_activities, create_activity))
        .routes(routes!(get_activity, update_activity, delete_activity))
}

/// Longest plausible single activity: 1000 hours, 100 000 km.
#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ListActivitiesParams {
    /// Only activities of this bike.
    bike_id: Option<Uuid>,
    /// `true`: only activities without a bike.
    #[serde(default)]
    unassigned: bool,
    /// Only activities that started at or after this time.
    #[param(value_type = Option<Timestamp>)]
    from: Option<Timestamp>,
    /// Only activities that started before this time.
    #[param(value_type = Option<Timestamp>)]
    to: Option<Timestamp>,
}

/// Cursor key: start time in microseconds and id of the last item.
fn cursor_key(a: &Activity) -> String {
    let micros = a.started_at.0.unix_timestamp_nanos() / 1_000;
    format!("{micros}|{}", a.id)
}

fn parse_cursor(raw: &str) -> Result<(OffsetDateTime, Uuid), ApiError> {
    let invalid = || ApiError::invalid("invalid_cursor");
    let (micros, id) = raw.split_once('|').ok_or_else(invalid)?;
    let micros: i128 = micros.parse().map_err(|_| invalid())?;
    let at = OffsetDateTime::from_unix_timestamp_nanos(micros * 1_000).map_err(|_| invalid())?;
    Ok((at, id.parse().map_err(|_| invalid())?))
}

/// List activities, newest first.
#[utoipa::path(
    get,
    path = "/activities",
    tag = "activities",
    params(ListActivitiesParams, PageParams),
    responses(
        (status = 200, description = "Activities, newest first", body = Page<Activity>),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_activities(
    State(state): State<AppState>,
    auth: CurrentUser,
    QueryParams(filter): QueryParams<ListActivitiesParams>,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<Activity>>, ApiError> {
    let limit = page.limit()?;
    let after = page.cursor()?.as_deref().map(parse_cursor).transpose()?;
    if filter.unassigned && filter.bike_id.is_some() {
        return Err(ApiError::invalid("invalid_query"));
    }

    let filter = ActivityFilter {
        bike_id: filter.bike_id,
        unassigned: filter.unassigned,
        from: filter.from.map(|t| t.0),
        to: filter.to.map(|t| t.0),
    };
    let activities =
        store::list(&state.db, auth.user_id, filter, after, i64::from(limit) + 1).await?;
    Ok(Json(Page::new(activities, limit, cursor_key)))
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateActivity {
    /// Omitted: the default bike, if there is one. `null`: unassigned.
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Uuid>)]
    bike_id: Option<Option<Uuid>>,
    r#type: ActivityType,
    #[serde(default)]
    name: Option<String>,
    started_at: Timestamp,
    /// Metres.
    #[schema(minimum = 0)]
    distance: i64,
    /// Seconds.
    #[schema(minimum = 0)]
    moving_time: i64,
    /// Seconds from start to end, pauses included; at least `moving_time`,
    /// which is also the default.
    #[serde(default)]
    #[schema(minimum = 0)]
    elapsed_time: Option<i64>,
    /// Metres climbed.
    #[serde(default)]
    #[schema(minimum = 0)]
    elevation_gain: Option<i64>,
    /// Metres descended.
    #[serde(default)]
    #[schema(minimum = 0)]
    elevation_loss: Option<i64>,
    #[serde(default)]
    start: Option<Point>,
    /// `true` deletes the activities this one overlaps instead of failing
    /// with `409`: the user chose to keep the new one.
    #[serde(default)]
    replace_overlapping: bool,
}

/// Record an activity by hand.
#[utoipa::path(
    post,
    path = "/activities",
    tag = "activities",
    request_body = CreateActivity,
    responses(
        (status = 201, description = "Created", body = Activity),
        (status = 409, description = "`duplicate_activity` (the same ride is already there) or `activity_overlap` (overlaps other activities); `conflicts` names them. Retry with `replace_overlapping` to keep the new one.", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed, e.g. `unknown_bike`, `invalid_distance` or `invalid_elapsed_time`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_activity(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateActivity>,
) -> Result<(StatusCode, Json<Activity>), ApiError> {
    let mut tx = state.db.begin().await?;
    let bike_id = match req.bike_id {
        Some(bike_id) => bike_id,
        None => bikes::default_bike(&mut tx, auth.user_id).await?,
    };
    let new = NewActivity {
        bike_id,
        r#type: req.r#type,
        name: req.name,
        started_at: req.started_at.0,
        distance: req.distance,
        moving_time: req.moving_time,
        elapsed_time: req.elapsed_time.unwrap_or(req.moving_time),
        elevation_gain: req.elevation_gain,
        elevation_loss: req.elevation_loss,
        start: req.start,
        source: Source::Manual,
        external_id: None,
        source_gear_id: None,
        origin: None,
        device_name: None,
    }
    .validated()?;
    let activity = store::create(&mut tx, auth.user_id, &new, req.replace_overlapping).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(activity)))
}

/// Get an activity.
#[utoipa::path(
    get,
    path = "/activities/{id}",
    tag = "activities",
    params(("id" = Uuid, Path, description = "Activity id")),
    responses(
        (status = 200, description = "The activity", body = Activity),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_activity(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<Activity>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(store::load(&mut db, auth.user_id, id).await?))
}

/// Merge patch of an activity: absent keeps, `null` clears.
#[derive(Debug, Deserialize, ToSchema)]
struct UpdateActivity {
    /// Another bike, or `null` to unassign.
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Uuid>)]
    bike_id: Option<Option<Uuid>>,
    r#type: Option<ActivityType>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    name: Option<Option<String>>,
    started_at: Option<Timestamp>,
    #[schema(minimum = 0)]
    distance: Option<i64>,
    #[schema(minimum = 0)]
    moving_time: Option<i64>,
    /// If only `moving_time` grows past it, `elapsed_time` grows along.
    #[schema(minimum = 0)]
    elapsed_time: Option<i64>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<i64>, minimum = 0)]
    elevation_gain: Option<Option<i64>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<i64>, minimum = 0)]
    elevation_loss: Option<Option<i64>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Point>)]
    start: Option<Option<Point>>,
}

/// Update an activity (JSON merge patch), e.g. assign it to another bike.
///
/// Imported activities can be corrected too; they keep their source and
/// external id, so importing the same file again still finds them.
#[utoipa::path(
    patch,
    path = "/activities/{id}",
    tag = "activities",
    params(("id" = Uuid, Path, description = "Activity id")),
    request_body = UpdateActivity,
    responses(
        (status = 200, description = "Updated", body = Activity),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`duplicate_activity` or `activity_overlap`: the new time overlaps other activities, named in `conflicts`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed, e.g. `unknown_bike`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_activity(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UpdateActivity>,
) -> Result<Json<Activity>, ApiError> {
    let mut tx = state.db.begin().await?;
    store::lock_user(&mut tx, auth.user_id).await?;
    let stored = store::load(&mut tx, auth.user_id, id).await?;
    let new = NewActivity {
        bike_id: req.bike_id.unwrap_or(stored.bike_id),
        r#type: req.r#type.unwrap_or(stored.r#type),
        name: req.name.unwrap_or_else(|| stored.name.clone()),
        started_at: req.started_at.unwrap_or(stored.started_at).0,
        distance: req.distance.unwrap_or(stored.distance),
        moving_time: req.moving_time.unwrap_or(stored.moving_time),
        elapsed_time: req.elapsed_time.unwrap_or_else(|| {
            stored
                .elapsed_time
                .max(req.moving_time.unwrap_or(stored.moving_time))
        }),
        elevation_gain: req.elevation_gain.unwrap_or(stored.elevation_gain),
        elevation_loss: req.elevation_loss.unwrap_or(stored.elevation_loss),
        start: req.start.unwrap_or(stored.start),
        source: stored.source,
        external_id: stored.external_id.clone(),
        source_gear_id: None,
        origin: None,
        device_name: None,
    }
    .validated()?;
    if req.bike_id.is_some() {
        bikes::check_bike(&mut tx, auth.user_id, new.bike_id).await?;
    }
    let activity = store::update(&mut tx, auth.user_id, &stored, &new).await?;
    tx.commit().await?;
    Ok(Json(activity))
}

/// Delete an activity.
///
/// Deleting an imported activity does not block importing it again.
#[utoipa::path(
    delete,
    path = "/activities/{id}",
    tag = "activities",
    params(("id" = Uuid, Path, description = "Activity id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_activity(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    if store::delete(&mut tx, auth.user_id, &[id]).await? == 0 {
        return Err(ApiError::not_found());
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_round_trip() {
        let at = time::macros::datetime!(2027-03-01 10:00:00.123456 UTC);
        let id = Uuid::now_v7();
        let raw = format!("{}|{id}", at.unix_timestamp_nanos() / 1_000);
        assert_eq!(parse_cursor(&raw).unwrap(), (at, id));
        assert!(parse_cursor("nope").is_err());
        assert!(parse_cursor("12|nope").is_err());
    }
}
