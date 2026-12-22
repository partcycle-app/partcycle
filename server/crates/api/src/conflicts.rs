//! The "to resolve" list: imported rides that overlap existing activities
//! without being the same ride.
//!
//! Imports never ask per ride. A conflicting ride is parked in
//! `activity_conflict` and the user decides later: keep it (it replaces the
//! activities it overlaps) or drop it.

use axum::{Json, extract::State, http::StatusCode};
use domain::{
    activity::{ActivityType, Source},
    timestamp::Timestamp,
};
use serde::Serialize;
use sqlx::{PgConnection, Postgres, Transaction};
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    activities::{self, Activity, NewActivity, Point},
    auth::CurrentUser,
    error::{ApiError, IdPath, Problem, QueryParams},
    notifications::activity_conflicts::{ActivityConflicts, ConflictItem},
    pagination::{Page, PageParams},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_conflicts))
        .routes(routes!(get_conflict, drop_conflict))
        .routes(routes!(accept_conflict))
}

/// Parks a ride that overlaps other activities, or refreshes the entry if
/// the same ride (source and external id) is already waiting. Returns its id
/// and whether it is new (not a refresh).
pub async fn park(
    db: &mut PgConnection,
    user_id: Uuid,
    new: &NewActivity,
) -> Result<(Uuid, bool), ApiError> {
    let parked = sqlx::query_as(
        "INSERT INTO activity_conflict (user_id, bike_id, type, name, started_at, ended_at,
                                        moving_time, distance, elevation_gain, elevation_loss,
                                        start_lat, start_lon, source, external_id,
                                        source_gear_id, origin, device_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $17, $10, $11, $12, $13, $14, $15, $16)
         ON CONFLICT (user_id, source, external_id) DO UPDATE
         SET bike_id = EXCLUDED.bike_id, type = EXCLUDED.type, name = EXCLUDED.name,
             started_at = EXCLUDED.started_at, ended_at = EXCLUDED.ended_at,
             moving_time = EXCLUDED.moving_time, distance = EXCLUDED.distance,
             elevation_gain = EXCLUDED.elevation_gain,
             elevation_loss = EXCLUDED.elevation_loss, start_lat = EXCLUDED.start_lat,
             start_lon = EXCLUDED.start_lon, source_gear_id = EXCLUDED.source_gear_id,
             origin = EXCLUDED.origin, device_name = EXCLUDED.device_name
         RETURNING id, xmax = 0",
    )
    .bind(user_id)
    .bind(new.bike_id)
    .bind(new.r#type)
    .bind(&new.name)
    .bind(new.started_at)
    .bind(new.ended_at())
    .bind(new.moving_time)
    .bind(new.distance)
    .bind(new.elevation_gain)
    .bind(new.start.map(|p| p.lat))
    .bind(new.start.map(|p| p.lon))
    .bind(new.source)
    .bind(new.external_id.as_deref().unwrap_or_default())
    .bind(&new.source_gear_id)
    .bind(&new.origin)
    .bind(&new.device_name)
    .bind(new.elevation_loss)
    .fetch_one(db)
    .await?;
    Ok(parked)
}

/// Drops a parked entry of the same ride, e.g. once it was stored after all.
pub async fn forget(
    db: &mut PgConnection,
    user_id: Uuid,
    new: &NewActivity,
) -> Result<(), ApiError> {
    sqlx::query(
        "DELETE FROM activity_conflict WHERE user_id = $1 AND source = $2 AND external_id = $3",
    )
    .bind(user_id)
    .bind(new.source)
    .bind(new.external_id.as_deref().unwrap_or_default())
    .execute(db)
    .await?;
    Ok(())
}

/// The ride waiting to be stored, as the import read it.
#[derive(Debug, Serialize, ToSchema)]
pub struct IncomingActivity {
    pub bike_id: Option<Uuid>,
    pub r#type: ActivityType,
    pub name: Option<String>,
    pub started_at: Timestamp,
    /// Metres.
    pub distance: i64,
    /// Seconds.
    pub moving_time: i64,
    /// Seconds.
    pub elapsed_time: i64,
    /// Metres climbed.
    pub elevation_gain: Option<i64>,
    /// Metres descended.
    pub elevation_loss: Option<i64>,
    pub start: Option<Point>,
    pub source: Source,
    pub external_id: String,
}

/// An imported ride and the activities it overlaps.
#[derive(Debug, Serialize, ToSchema)]
pub struct ActivityConflict {
    pub id: Uuid,
    pub created_at: Timestamp,
    pub incoming: IncomingActivity,
    /// The activities it overlaps now; empty if they were deleted meanwhile.
    pub existing: Vec<Activity>,
}

#[derive(sqlx::FromRow)]
struct ConflictRow {
    id: Uuid,
    bike_id: Option<Uuid>,
    r#type: ActivityType,
    name: Option<String>,
    started_at: OffsetDateTime,
    ended_at: OffsetDateTime,
    moving_time: i32,
    distance: i64,
    elevation_gain: Option<i32>,
    elevation_loss: Option<i32>,
    start_lat: Option<f64>,
    start_lon: Option<f64>,
    source: Source,
    external_id: String,
    source_gear_id: Option<String>,
    origin: Option<String>,
    device_name: Option<String>,
    created_at: OffsetDateTime,
}

impl ConflictRow {
    fn new_activity(&self) -> NewActivity {
        NewActivity {
            bike_id: self.bike_id,
            r#type: self.r#type,
            name: self.name.clone(),
            started_at: self.started_at,
            distance: self.distance,
            moving_time: self.moving_time.into(),
            elapsed_time: (self.ended_at - self.started_at).whole_seconds(),
            elevation_gain: self.elevation_gain.map(i64::from),
            elevation_loss: self.elevation_loss.map(i64::from),
            start: self
                .start_lat
                .zip(self.start_lon)
                .map(|(lat, lon)| Point { lat, lon }),
            source: self.source,
            external_id: Some(self.external_id.clone()),
            source_gear_id: self.source_gear_id.clone(),
            origin: self.origin.clone(),
            device_name: self.device_name.clone(),
        }
    }
}

const CONFLICT_COLUMNS: &str = "id, bike_id, type, name, started_at, ended_at, moving_time, \
     distance, elevation_gain, elevation_loss, start_lat, start_lon, source, external_id, \
     source_gear_id, origin, device_name, created_at";

async fn load_row(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<ConflictRow, ApiError> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {CONFLICT_COLUMNS} FROM activity_conflict WHERE id = $1 AND user_id = $2"
    )))
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(ApiError::not_found)
}

async fn to_response(
    db: &mut PgConnection,
    user_id: Uuid,
    row: ConflictRow,
) -> Result<ActivityConflict, ApiError> {
    let new = row.new_activity();
    let ids = activities::find_clash(db, user_id, &new, None).await?.ids();
    let mut existing = Vec::with_capacity(ids.len());
    for id in ids {
        existing.push(activities::load_activity(db, user_id, id).await?);
    }
    Ok(ActivityConflict {
        id: row.id,
        created_at: row.created_at.into(),
        incoming: IncomingActivity {
            bike_id: new.bike_id,
            r#type: new.r#type,
            name: new.name,
            started_at: new.started_at.into(),
            distance: new.distance,
            moving_time: new.moving_time,
            elapsed_time: new.elapsed_time,
            elevation_gain: new.elevation_gain,
            elevation_loss: new.elevation_loss,
            start: new.start,
            source: new.source,
            external_id: row.external_id,
        },
        existing,
    })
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
    let after = page
        .cursor()?
        .map(|c| {
            c.parse::<Uuid>()
                .map_err(|_| ApiError::invalid("invalid_cursor"))
        })
        .transpose()?;
    let mut db = state.db.acquire().await?;
    let rows: Vec<ConflictRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {CONFLICT_COLUMNS} FROM activity_conflict
         WHERE user_id = $1 AND ($2::uuid IS NULL OR id > $2)
         ORDER BY id LIMIT $3"
    )))
    .bind(auth.user_id)
    .bind(after)
    .bind(i64::from(limit) + 1)
    .fetch_all(&mut *db)
    .await?;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(to_response(&mut db, auth.user_id, row).await?);
    }
    Ok(Json(Page::new(items, limit, |c| c.id.to_string())))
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
    let row = load_row(&mut db, auth.user_id, id).await?;
    Ok(Json(to_response(&mut db, auth.user_id, row).await?))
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
    activities::lock_user(&mut tx, auth.user_id).await?;
    let row = load_row(&mut tx, auth.user_id, id).await?;
    let new = row.new_activity();
    let clash = activities::find_clash(&mut tx, auth.user_id, &new, None).await?;
    activities::delete_activities(&mut tx, auth.user_id, &clash.ids()).await?;
    let activity_id = new.insert(&mut tx, auth.user_id).await?;
    sqlx::query("DELETE FROM activity_conflict WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let activity = activities::load_activity(&mut tx, auth.user_id, activity_id).await?;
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
    let dropped: Option<(Source, String)> = sqlx::query_as(
        "DELETE FROM activity_conflict WHERE id = $1 AND user_id = $2
         RETURNING source, external_id",
    )
    .bind(id)
    .bind(auth.user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((source, external_id)) = dropped else {
        return Err(ApiError::not_found());
    };
    // A sync reads overlapping windows; it must not bring the ride back.
    activities::dismiss_external(&mut tx, auth.user_id, source, &external_id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The items of `conflicts` that still wait for the user (limited to
/// `only` if given), or `None` if none does.
pub async fn still_open(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    conflicts: &ActivityConflicts,
    only: Option<&[Uuid]>,
) -> sqlx::Result<Option<ActivityConflicts>> {
    let wanted: Vec<Uuid> = conflicts
        .items
        .iter()
        .map(|i| i.conflict_id)
        .filter(|id| only.is_none_or(|only| only.contains(id)))
        .collect();
    let open: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM activity_conflict WHERE user_id = $1 AND id = ANY($2)")
            .bind(user_id)
            .bind(&wanted)
            .fetch_all(&mut **tx)
            .await?;
    let items: Vec<ConflictItem> = conflicts
        .items
        .iter()
        .filter(|i| open.contains(&i.conflict_id))
        .cloned()
        .collect();
    Ok((!items.is_empty()).then_some(ActivityConflicts {
        source: conflicts.source,
        items,
    }))
}
