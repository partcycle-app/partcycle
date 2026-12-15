//! Activities: one slim summary per ride.
//!
//! Only what usage and wear weighting need is stored: start time, distance,
//! moving time, elevation gain, type, bike, start point and where the ride came
//! from. Tracks, streams and source files are never kept. Usage of bikes and
//! components is computed from these rows on read (see [`crate::usage`]).

use std::str::FromStr;

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
// Dynamic SQL below only splices in constant fragments; values are bound.
use sqlx::{AssertSqlSafe, PgConnection};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
    fields::{self, MAX_NAME_LEN, Timestamp, nullable},
    pagination::{Page, PageParams},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_activities, create_activity))
        .routes(routes!(get_activity, update_activity, delete_activity))
}

/// Two activities of one user that start at most this far apart are the
/// same ride, recorded or imported twice.
pub const DUPLICATE_WINDOW_SECS: i64 = 120;

/// Longest plausible single activity: 1000 hours, 100 000 km.
const MAX_MOVING_TIME: i64 = 3_600_000;
const MAX_DISTANCE: i64 = 100_000_000;
const MAX_ELEVATION: i64 = 1_000_000;

/// Kind of ride. Decides which components count it, e.g. tyres ignore
/// `virtual_ride` (see `counted_activity_types` of the component types).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ActivityType {
    Ride,
    GravelRide,
    MtbRide,
    EBikeRide,
    EMtbRide,
    /// Indoor on a trainer, real or virtual course.
    VirtualRide,
}

impl ActivityType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ride => "ride",
            Self::GravelRide => "gravel_ride",
            Self::MtbRide => "mtb_ride",
            Self::EBikeRide => "e_bike_ride",
            Self::EMtbRide => "e_mtb_ride",
            Self::VirtualRide => "virtual_ride",
        }
    }
}

impl FromStr for ActivityType {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        Ok(match s {
            "ride" => Self::Ride,
            "gravel_ride" => Self::GravelRide,
            "mtb_ride" => Self::MtbRide,
            "e_bike_ride" => Self::EBikeRide,
            "e_mtb_ride" => Self::EMtbRide,
            "virtual_ride" => Self::VirtualRide,
            _ => return Err(()),
        })
    }
}

/// Where an activity came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Entered by hand.
    Manual,
    Fit,
    Gpx,
    Tcx,
    /// Strava bulk export (`activities.csv`).
    Strava,
    Intervals,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Fit => "fit",
            Self::Gpx => "gpx",
            Self::Tcx => "tcx",
            Self::Strava => "strava",
            Self::Intervals => "intervals",
        }
    }
}

impl FromStr for Source {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        Ok(match s {
            "manual" => Self::Manual,
            "fit" => Self::Fit,
            "gpx" => Self::Gpx,
            "tcx" => Self::Tcx,
            "strava" => Self::Strava,
            "intervals" => Self::Intervals,
            _ => return Err(()),
        })
    }
}

/// A position in WGS 84 degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Point {
    #[schema(minimum = -90, maximum = 90, example = 47.99)]
    pub lat: f64,
    #[schema(minimum = -180, maximum = 180, example = 7.85)]
    pub lon: f64,
}

impl Point {
    fn validated(self) -> Result<Self, ApiError> {
        if (-90.0..=90.0).contains(&self.lat) && (-180.0..=180.0).contains(&self.lon) {
            Ok(self)
        } else {
            Err(ApiError::invalid("invalid_start"))
        }
    }
}

/// One ride as a summary.
#[derive(Debug, Serialize, ToSchema)]
pub struct Activity {
    pub id: Uuid,
    /// The bike it was ridden on; `null` while unassigned.
    pub bike_id: Option<Uuid>,
    pub r#type: ActivityType,
    #[schema(example = "Feierabendrunde")]
    pub name: Option<String>,
    pub started_at: Timestamp,
    /// Metres.
    pub distance: i64,
    /// Seconds in motion.
    pub moving_time: i64,
    /// Metres climbed.
    pub elevation: Option<i64>,
    /// First recorded position, used for the weather at the ride.
    pub start: Option<Point>,
    pub source: Source,
    /// Id of the activity at its source, e.g. the Strava activity id;
    /// `null` for manual entries.
    pub external_id: Option<String>,
    pub created_at: Timestamp,
}

#[derive(Debug, sqlx::FromRow)]
struct ActivityRow {
    id: Uuid,
    bike_id: Option<Uuid>,
    r#type: String,
    name: Option<String>,
    started_at: OffsetDateTime,
    distance: i64,
    moving_time: i32,
    elevation: Option<i32>,
    start_lat: Option<f64>,
    start_lon: Option<f64>,
    source: String,
    external_id: Option<String>,
    created_at: OffsetDateTime,
}

impl ActivityRow {
    fn into_activity(self) -> Result<Activity, ApiError> {
        Ok(Activity {
            id: self.id,
            bike_id: self.bike_id,
            r#type: self.r#type.parse().map_err(|()| {
                anyhow::anyhow!("unknown activity type {:?} in database", self.r#type)
            })?,
            name: self.name,
            started_at: self.started_at.into(),
            distance: self.distance,
            moving_time: self.moving_time.into(),
            elevation: self.elevation.map(i64::from),
            start: self
                .start_lat
                .zip(self.start_lon)
                .map(|(lat, lon)| Point { lat, lon }),
            source: self
                .source
                .parse()
                .map_err(|()| anyhow::anyhow!("unknown source {:?} in database", self.source))?,
            external_id: self.external_id,
            created_at: self.created_at.into(),
        })
    }
}

const ACTIVITY_COLUMNS: &str = "a.id, a.bike_id, a.type, a.name, a.started_at, a.distance, \
     a.moving_time, a.elevation, a.start_lat, a.start_lon, a.source, a.external_id, a.created_at";

async fn load_activity(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Activity, ApiError> {
    let row: ActivityRow = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {ACTIVITY_COLUMNS} FROM activity a WHERE a.user_id = $1 AND a.id = $2"
    )))
    .bind(user_id)
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or_else(ApiError::not_found)?;
    row.into_activity()
}

/// Validated values of an activity, ready to be written.
#[derive(Debug, Clone)]
pub struct NewActivity {
    pub bike_id: Option<Uuid>,
    pub r#type: ActivityType,
    pub name: Option<String>,
    pub started_at: OffsetDateTime,
    pub distance: i64,
    pub moving_time: i64,
    pub elevation: Option<i64>,
    pub start: Option<Point>,
    pub source: Source,
    pub external_id: Option<String>,
}

impl NewActivity {
    /// Checks ranges and normalises texts. The bike is checked separately
    /// with [`check_bike`].
    pub fn validated(mut self) -> Result<Self, ApiError> {
        self.name = fields::optional_text(self.name.as_deref(), MAX_NAME_LEN, "invalid_name")?;
        if !(0..=MAX_DISTANCE).contains(&self.distance) {
            return Err(ApiError::invalid("invalid_distance"));
        }
        if !(0..=MAX_MOVING_TIME).contains(&self.moving_time) {
            return Err(ApiError::invalid("invalid_moving_time"));
        }
        if self
            .elevation
            .is_some_and(|e| !(0..=MAX_ELEVATION).contains(&e))
        {
            return Err(ApiError::invalid("invalid_elevation"));
        }
        self.start = self.start.map(Point::validated).transpose()?;
        Ok(self)
    }

    /// Inserts the activity and returns its id. Run [`lock_user`] and
    /// [`find_duplicate`] in the same transaction first.
    pub async fn insert(&self, db: &mut PgConnection, user_id: Uuid) -> Result<Uuid, ApiError> {
        let id = sqlx::query_scalar(
            "INSERT INTO activity (user_id, bike_id, type, name, started_at, distance,
                                   moving_time, elevation, start_lat, start_lon, source,
                                   external_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
             RETURNING id",
        )
        .bind(user_id)
        .bind(self.bike_id)
        .bind(self.r#type.as_str())
        .bind(&self.name)
        .bind(self.started_at)
        .bind(self.distance)
        .bind(self.moving_time as i32)
        .bind(self.elevation.map(|e| e as i32))
        .bind(self.start.map(|p| p.lat))
        .bind(self.start.map(|p| p.lon))
        .bind(self.source.as_str())
        .bind(&self.external_id)
        .fetch_one(db)
        .await?;
        Ok(id)
    }
}

/// Serialises writes of one user's activities until the transaction ends, so
/// the duplicate check and the insert cannot interleave with another request.
pub async fn lock_user(db: &mut PgConnection, user_id: Uuid) -> Result<(), ApiError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text, 0))")
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

/// The activity of the user that is the same ride: the same source and
/// external id, or a start within [`DUPLICATE_WINDOW_SECS`]. `except` leaves
/// out the activity being edited.
pub async fn find_duplicate(
    db: &mut PgConnection,
    user_id: Uuid,
    started_at: OffsetDateTime,
    external: Option<(Source, &str)>,
    except: Option<Uuid>,
) -> Result<Option<Uuid>, ApiError> {
    let id = sqlx::query_scalar(
        "SELECT id FROM activity
         WHERE user_id = $1 AND ($5::uuid IS NULL OR id <> $5)
           AND ((source = $3 AND external_id = $4)
                OR started_at BETWEEN $2 - make_interval(secs => $6)
                                  AND $2 + make_interval(secs => $6))
         ORDER BY (source = $3 AND external_id = $4) DESC NULLS LAST,
                  abs(extract(epoch FROM started_at - $2))
         LIMIT 1",
    )
    .bind(user_id)
    .bind(started_at)
    .bind(external.map(|(s, _)| s.as_str()))
    .bind(external.map(|(_, id)| id))
    .bind(except)
    .bind(DUPLICATE_WINDOW_SECS as f64)
    .fetch_optional(db)
    .await?;
    Ok(id)
}

/// Checks that `bike_id` is one of the user's bikes (`unknown_bike` otherwise).
pub async fn check_bike(
    db: &mut PgConnection,
    user_id: Uuid,
    bike_id: Option<Uuid>,
) -> Result<(), ApiError> {
    let Some(bike_id) = bike_id else {
        return Ok(());
    };
    let found: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM component WHERE id = $1 AND user_id = $2 AND type = 'bike'",
    )
    .bind(bike_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    found.map(|_| ()).ok_or(ApiError::invalid("unknown_bike"))
}

/// The user's default bike, if there is one.
pub async fn default_bike(db: &mut PgConnection, user_id: Uuid) -> Result<Option<Uuid>, ApiError> {
    let id = sqlx::query_scalar(
        "SELECT c.id FROM component c JOIN bike_profile bp ON bp.component_id = c.id
         WHERE c.user_id = $1 AND bp.is_default",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(id)
}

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

    let rows: Vec<ActivityRow> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {ACTIVITY_COLUMNS} FROM activity a
         WHERE a.user_id = $1
           AND ($2::uuid IS NULL OR a.bike_id = $2)
           AND (NOT $3 OR a.bike_id IS NULL)
           AND ($4::timestamptz IS NULL OR a.started_at >= $4)
           AND ($5::timestamptz IS NULL OR a.started_at < $5)
           AND ($6::timestamptz IS NULL OR (a.started_at, a.id) < ($6, $7))
         ORDER BY a.started_at DESC, a.id DESC
         LIMIT $8"
    )))
    .bind(auth.user_id)
    .bind(filter.bike_id)
    .bind(filter.unassigned)
    .bind(filter.from.map(|t| t.0))
    .bind(filter.to.map(|t| t.0))
    .bind(after.map(|(at, _)| at))
    .bind(after.map(|(_, id)| id))
    .bind(i64::from(limit) + 1)
    .fetch_all(&state.db)
    .await?;

    let activities = rows
        .into_iter()
        .map(ActivityRow::into_activity)
        .collect::<Result<Vec<_>, _>>()?;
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
    /// Metres climbed.
    #[serde(default)]
    #[schema(minimum = 0)]
    elevation: Option<i64>,
    #[serde(default)]
    start: Option<Point>,
}

/// Record an activity by hand.
#[utoipa::path(
    post,
    path = "/activities",
    tag = "activities",
    request_body = CreateActivity,
    responses(
        (status = 201, description = "Created", body = Activity),
        (status = 409, description = "`duplicate_activity`: another activity starts within two minutes", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed, e.g. `unknown_bike` or `invalid_distance`", body = Problem, content_type = "application/problem+json"),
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
        None => default_bike(&mut tx, auth.user_id).await?,
    };
    let new = NewActivity {
        bike_id,
        r#type: req.r#type,
        name: req.name,
        started_at: req.started_at.0,
        distance: req.distance,
        moving_time: req.moving_time,
        elevation: req.elevation,
        start: req.start,
        source: Source::Manual,
        external_id: None,
    }
    .validated()?;
    check_bike(&mut tx, auth.user_id, new.bike_id).await?;
    lock_user(&mut tx, auth.user_id).await?;
    if find_duplicate(&mut tx, auth.user_id, new.started_at, None, None)
        .await?
        .is_some()
    {
        return Err(ApiError::conflict("duplicate_activity"));
    }
    let id = new.insert(&mut tx, auth.user_id).await?;
    let activity = load_activity(&mut tx, auth.user_id, id).await?;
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
    Ok(Json(load_activity(&mut db, auth.user_id, id).await?))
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
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<i64>, minimum = 0)]
    elevation: Option<Option<i64>>,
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
        (status = 409, description = "`duplicate_activity`: the new start time is within two minutes of another activity", body = Problem, content_type = "application/problem+json"),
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
    lock_user(&mut tx, auth.user_id).await?;
    let stored = load_activity(&mut tx, auth.user_id, id).await?;
    let new = NewActivity {
        bike_id: req.bike_id.unwrap_or(stored.bike_id),
        r#type: req.r#type.unwrap_or(stored.r#type),
        name: req.name.unwrap_or(stored.name),
        started_at: req.started_at.unwrap_or(stored.started_at).0,
        distance: req.distance.unwrap_or(stored.distance),
        moving_time: req.moving_time.unwrap_or(stored.moving_time),
        elevation: req.elevation.unwrap_or(stored.elevation),
        start: req.start.unwrap_or(stored.start),
        source: stored.source,
        external_id: stored.external_id,
    }
    .validated()?;
    if req.bike_id.is_some() {
        check_bike(&mut tx, auth.user_id, new.bike_id).await?;
    }
    if new.started_at != stored.started_at.0
        && find_duplicate(&mut tx, auth.user_id, new.started_at, None, Some(id))
            .await?
            .is_some()
    {
        return Err(ApiError::conflict("duplicate_activity"));
    }
    sqlx::query(
        "UPDATE activity
         SET bike_id = $2, type = $3, name = $4, started_at = $5, distance = $6,
             moving_time = $7, elevation = $8, start_lat = $9, start_lon = $10
         WHERE id = $1",
    )
    .bind(id)
    .bind(new.bike_id)
    .bind(new.r#type.as_str())
    .bind(&new.name)
    .bind(new.started_at)
    .bind(new.distance)
    .bind(new.moving_time as i32)
    .bind(new.elevation.map(|e| e as i32))
    .bind(new.start.map(|p| p.lat))
    .bind(new.start.map(|p| p.lon))
    .execute(&mut *tx)
    .await?;
    let activity = load_activity(&mut tx, auth.user_id, id).await?;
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
    let deleted = sqlx::query("DELETE FROM activity WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(auth.user_id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if deleted == 0 {
        return Err(ApiError::not_found());
    }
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

    #[test]
    fn types_round_trip() {
        for t in [
            ActivityType::Ride,
            ActivityType::GravelRide,
            ActivityType::MtbRide,
            ActivityType::EBikeRide,
            ActivityType::EMtbRide,
            ActivityType::VirtualRide,
        ] {
            assert_eq!(t.as_str().parse::<ActivityType>(), Ok(t));
            assert_eq!(serde_json::to_value(t).unwrap(), t.as_str());
        }
    }
}
