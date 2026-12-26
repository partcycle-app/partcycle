//! Parking, listing and resolving conflicts in the database.

use std::{collections::HashMap, slice};

use domain::{
    activity::{ActivityType, Source},
    timestamp::Timestamp,
};
use serde::Serialize;
use sqlx::{AssertSqlSafe, PgConnection, Postgres, Transaction, postgres::PgBindIterExt};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    activities::store::{
        self as activities, ACTIVITY_COLUMNS, Activity, ActivityRow, NEW_COLUMNS, NewActivity,
        Point, SELECT_NEW, column_values,
    },
    error::ApiError,
    notifications::activity_conflicts::{ActivityConflicts, ConflictItem},
};

/// Parks a ride that overlaps other activities, or refreshes the entry if
/// the same ride (source and external id) is already waiting. Returns its id
/// and whether it is new (not a refresh).
pub async fn park(
    db: &mut PgConnection,
    user_id: Uuid,
    new: &NewActivity,
) -> Result<(Uuid, bool), ApiError> {
    let values = column_values(user_id, slice::from_ref(new))?;
    let parked = sqlx::query_as_with(
        AssertSqlSafe(format!("{} RETURNING id, xmax = 0", park_sql())),
        values,
    )
    .fetch_one(db)
    .await?;
    Ok(parked)
}

/// Parks many rides at once, like [`park`]. Each ride (source and external
/// id) may be among them only once.
pub async fn park_all(
    db: &mut PgConnection,
    user_id: Uuid,
    new: &[NewActivity],
) -> Result<(), ApiError> {
    if new.is_empty() {
        return Ok(());
    }
    sqlx::query_with(AssertSqlSafe(park_sql()), column_values(user_id, new)?)
        .execute(db)
        .await?;
    Ok(())
}

fn park_sql() -> String {
    format!(
        "INSERT INTO activity_conflict (user_id, {NEW_COLUMNS}) {SELECT_NEW}
         ON CONFLICT (user_id, source, external_id) DO UPDATE
         SET bike_id = EXCLUDED.bike_id, type = EXCLUDED.type, name = EXCLUDED.name,
             started_at = EXCLUDED.started_at, ended_at = EXCLUDED.ended_at,
             moving_time = EXCLUDED.moving_time, distance = EXCLUDED.distance,
             elevation_gain = EXCLUDED.elevation_gain,
             elevation_loss = EXCLUDED.elevation_loss, start_lat = EXCLUDED.start_lat,
             start_lon = EXCLUDED.start_lon, source_gear_id = EXCLUDED.source_gear_id,
             origin = EXCLUDED.origin, device_name = EXCLUDED.device_name"
    )
}

/// Drops the parked entries of these rides, e.g. once they were stored after
/// all.
pub async fn forget(
    db: &mut PgConnection,
    user_id: Uuid,
    stored: &[NewActivity],
) -> Result<(), ApiError> {
    sqlx::query(
        "DELETE FROM activity_conflict c
         USING unnest($2::text[], $3::text[]) AS stored (source, external_id)
         WHERE c.user_id = $1 AND c.source = stored.source
           AND c.external_id = stored.external_id",
    )
    .bind(user_id)
    .bind(stored.iter().map(|a| a.source.as_str()).bind_iter())
    .bind(stored.iter().map(|a| a.external_id.as_deref()).bind_iter())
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

    fn into_conflict(self, existing: Vec<Activity>) -> ActivityConflict {
        let new = self.new_activity();
        ActivityConflict {
            id: self.id,
            created_at: self.created_at.into(),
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
                external_id: self.external_id,
            },
            existing,
        }
    }
}

const CONFLICT_COLUMNS: &str = "id, bike_id, type, name, started_at, ended_at, moving_time, \
     distance, elevation_gain, elevation_loss, start_lat, start_lon, source, external_id, \
     source_gear_id, origin, device_name, created_at";

async fn load_row(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<ConflictRow, ApiError> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {CONFLICT_COLUMNS} FROM activity_conflict WHERE id = $1 AND user_id = $2"
    )))
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(ApiError::not_found)
}

/// An activity that a conflict clashes with.
#[derive(sqlx::FromRow)]
struct ExistingRow {
    conflict_id: Uuid,
    /// The very ride of the conflict, stored meanwhile.
    is_same: bool,
    #[sqlx(flatten)]
    activity: ActivityRow,
}

/// Adds the activities that the rides clash with, by the rule of
/// [`find_clash`](activities::find_clash), with one query for all of them.
async fn with_existing(
    db: &mut PgConnection,
    user_id: Uuid,
    rows: Vec<ConflictRow>,
) -> Result<Vec<ActivityConflict>, ApiError> {
    let clashes: Vec<ExistingRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT c.id AS conflict_id, a.* FROM activity_conflict c
         CROSS JOIN LATERAL (
             SELECT true AS is_same, {ACTIVITY_COLUMNS} FROM activity a
             WHERE a.user_id = $1 AND a.source = c.source AND a.external_id = c.external_id
             UNION ALL
             SELECT false, {ACTIVITY_COLUMNS} FROM activity a
             WHERE a.user_id = $1 AND {}
         ) a
         WHERE c.user_id = $1 AND c.id = ANY ($2)
         ORDER BY a.is_same DESC, a.started_at",
        activities::overlaps_sql("c.started_at", "c.ended_at")
    )))
    .bind(user_id)
    .bind(rows.iter().map(|row| row.id).bind_iter())
    .fetch_all(db)
    .await?;

    let mut existing: HashMap<Uuid, (bool, Vec<Activity>)> = HashMap::new();
    for clash in clashes {
        let (found_same, found) = existing.entry(clash.conflict_id).or_default();
        // The same ride comes first and leaves out all others.
        if !*found_same {
            *found_same = clash.is_same;
            found.push(clash.activity.into_activity());
        }
    }
    Ok(rows
        .into_iter()
        .map(|row| {
            let (_, existing) = existing.remove(&row.id).unwrap_or_default();
            row.into_conflict(existing)
        })
        .collect())
}

/// How many rides wait for the user.
pub async fn count(db: &mut PgConnection, user_id: Uuid) -> Result<i64, ApiError> {
    let count = sqlx::query_scalar("SELECT count(*) FROM activity_conflict WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(db)
        .await?;
    Ok(count)
}

/// The user's conflicts, oldest first, those after the id `after`, at most
/// `limit`.
pub async fn list(
    db: &mut PgConnection,
    user_id: Uuid,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<ActivityConflict>, ApiError> {
    let rows: Vec<ConflictRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {CONFLICT_COLUMNS} FROM activity_conflict
         WHERE user_id = $1 AND ($2::uuid IS NULL OR id > $2)
         ORDER BY id LIMIT $3"
    )))
    .bind(user_id)
    .bind(after)
    .bind(limit)
    .fetch_all(&mut *db)
    .await?;
    with_existing(db, user_id, rows).await
}

/// One conflict with the activities it overlaps.
pub async fn load(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<ActivityConflict, ApiError> {
    let row = load_row(&mut *db, user_id, id).await?;
    let conflict = with_existing(db, user_id, vec![row]).await?.pop();
    conflict.ok_or_else(ApiError::not_found)
}

/// Stores the incoming ride in place of the activities it overlaps.
pub async fn accept(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<Activity, ApiError> {
    activities::lock_user(&mut *db, user_id).await?;
    let row = load_row(&mut *db, user_id, id).await?;
    let new = row.new_activity();
    let clash = activities::find_clash(&mut *db, user_id, &new, None).await?;
    activities::delete(&mut *db, user_id, &clash.ids()).await?;
    let activity_id = new.insert(&mut *db, user_id).await?;
    sqlx::query("DELETE FROM activity_conflict WHERE id = $1")
        .bind(id)
        .execute(&mut *db)
        .await?;
    activities::load(db, user_id, activity_id).await
}

/// Drops the incoming ride, so that a sync does not bring it back.
pub async fn discard(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let dropped: Option<(Source, String)> = sqlx::query_as(
        "DELETE FROM activity_conflict WHERE id = $1 AND user_id = $2
         RETURNING source, external_id",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?;
    let Some((source, external_id)) = dropped else {
        return Err(ApiError::not_found());
    };
    // A sync reads overlapping windows; it must not bring the ride back.
    activities::dismiss_external(db, user_id, source, &external_id).await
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
