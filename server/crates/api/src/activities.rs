//! Activities: one slim summary per ride.
//!
//! Only what usage and wear weighting need is stored: start time, distance,
//! moving time, elevation gain and loss, type, bike, start point and where
//! the ride came from. Tracks, streams and source files are never kept. Usage of bikes and
//! components is computed from these rows on read (see [`crate::usage`]).
//!
//! A user's activities never overlap in time: one person rides one bike at a
//! time. A new activity that overlaps another is either the same ride
//! recorded twice ([`Clash::Duplicate`], nearly identical) or a conflict the
//! user has to resolve ([`Clash::Overlap`]).

use std::str::FromStr;

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
// Dynamic SQL below only splices in constant fragments; values are bound.
use sqlx::{AssertSqlSafe, PgConnection};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::fields::saturating_i64;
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

/// Two overlapping activities are the same ride if their time intervals
/// share at least this fraction (intersection over union) ...
pub const SAME_RIDE_MIN_OVERLAP: f64 = 0.9;
/// ... and their distances differ by at most this fraction ...
pub const SAME_RIDE_MAX_DISTANCE_DIFF: f64 = 0.05;
/// ... or by at most this many metres (short rides, GPS noise).
pub const SAME_RIDE_MAX_DISTANCE_DIFF_M: i64 = 200;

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

impl From<import::RideType> for ActivityType {
    fn from(t: import::RideType) -> Self {
        use import::RideType as R;
        match t {
            R::Ride => Self::Ride,
            R::GravelRide => Self::GravelRide,
            R::MtbRide => Self::MtbRide,
            R::EBikeRide => Self::EBikeRide,
            R::EMtbRide => Self::EMtbRide,
            R::VirtualRide => Self::VirtualRide,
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

impl From<import::Format> for Source {
    fn from(f: import::Format) -> Self {
        match f {
            import::Format::Fit => Self::Fit,
            import::Format::Gpx => Self::Gpx,
            import::Format::Tcx => Self::Tcx,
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

impl From<import::Point> for Point {
    fn from(p: import::Point) -> Self {
        Self {
            lat: p.lat,
            lon: p.lon,
        }
    }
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
    /// Seconds from start to end, pauses included. The activity occupies
    /// `[started_at, started_at + elapsed_time)`.
    pub elapsed_time: i64,
    /// Metres climbed.
    pub elevation_gain: Option<i64>,
    /// Metres descended.
    pub elevation_loss: Option<i64>,
    /// First recorded position, used for the weather at the ride.
    pub start: Option<Point>,
    pub source: Source,
    /// Id of the activity at its source, e.g. the Strava activity id;
    /// `null` for manual entries.
    pub external_id: Option<String>,
    /// Where the source got it, for rides from Intervals.icu: e.g.
    /// `GARMIN_CONNECT`, `WAHOO`, `UPLOAD`. Show it as the ride's origin;
    /// Intervals' terms ask to keep this attribution (Garmin's in particular).
    #[schema(example = "GARMIN_CONNECT")]
    pub origin: Option<String>,
    /// Recording device as the source names it, e.g. `Edge 1050`.
    #[schema(example = "Edge 1050")]
    pub device_name: Option<String>,
    pub created_at: Timestamp,
}

#[derive(Debug, sqlx::FromRow)]
struct ActivityRow {
    id: Uuid,
    bike_id: Option<Uuid>,
    r#type: String,
    name: Option<String>,
    started_at: OffsetDateTime,
    ended_at: OffsetDateTime,
    distance: i64,
    moving_time: i32,
    elevation_gain: Option<i32>,
    elevation_loss: Option<i32>,
    start_lat: Option<f64>,
    start_lon: Option<f64>,
    source: String,
    external_id: Option<String>,
    origin: Option<String>,
    device_name: Option<String>,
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
            elapsed_time: (self.ended_at - self.started_at).whole_seconds(),
            elevation_gain: self.elevation_gain.map(i64::from),
            elevation_loss: self.elevation_loss.map(i64::from),
            start: self
                .start_lat
                .zip(self.start_lon)
                .map(|(lat, lon)| Point { lat, lon }),
            source: self
                .source
                .parse()
                .map_err(|()| anyhow::anyhow!("unknown source {:?} in database", self.source))?,
            external_id: self.external_id,
            origin: self.origin,
            device_name: self.device_name,
            created_at: self.created_at.into(),
        })
    }
}

const ACTIVITY_COLUMNS: &str = "a.id, a.bike_id, a.type, a.name, a.started_at, a.ended_at, a.distance, \
     a.moving_time, a.elevation_gain, a.elevation_loss, a.start_lat, a.start_lon, a.source, a.external_id, a.origin, a.device_name, a.created_at";

pub(crate) async fn load_activity(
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
    pub elapsed_time: i64,
    pub elevation_gain: Option<i64>,
    pub elevation_loss: Option<i64>,
    pub start: Option<Point>,
    pub source: Source,
    pub external_id: Option<String>,
    /// The ride's gear id at its source (Intervals), kept to follow later
    /// changes of the gear mapping.
    pub source_gear_id: Option<String>,
    /// Where the source got it and the recording device (Intervals).
    pub origin: Option<String>,
    pub device_name: Option<String>,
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
        if !(self.moving_time..=MAX_MOVING_TIME).contains(&self.elapsed_time) {
            return Err(ApiError::invalid("invalid_elapsed_time"));
        }
        if [self.elevation_gain, self.elevation_loss]
            .into_iter()
            .flatten()
            .any(|e| !(0..=MAX_ELEVATION).contains(&e))
        {
            return Err(ApiError::invalid("invalid_elevation"));
        }
        self.start = self.start.map(Point::validated).transpose()?;
        Ok(self)
    }

    pub fn ended_at(&self) -> OffsetDateTime {
        self.started_at + time::Duration::seconds(self.elapsed_time)
    }

    /// Inserts the activity and returns its id. Run [`lock_user`] and
    /// [`find_clash`] in the same transaction first.
    pub async fn insert(&self, db: &mut PgConnection, user_id: Uuid) -> Result<Uuid, ApiError> {
        let id = sqlx::query_scalar(
            "INSERT INTO activity (user_id, bike_id, type, name, started_at, ended_at, distance,
                                   moving_time, elevation_gain, elevation_loss, start_lat,
                                   start_lon, source, external_id, source_gear_id, origin,
                                   device_name)
             VALUES ($1, $2, $3, $4, $5, $13, $6, $7, $8, $17, $9, $10, $11, $12, $14, $15,
                     $16)
             RETURNING id",
        )
        .bind(user_id)
        .bind(self.bike_id)
        .bind(self.r#type.as_str())
        .bind(&self.name)
        .bind(self.started_at)
        .bind(self.distance)
        .bind(self.moving_time)
        .bind(self.elevation_gain)
        .bind(self.start.map(|p| p.lat))
        .bind(self.start.map(|p| p.lon))
        .bind(self.source.as_str())
        .bind(&self.external_id)
        .bind(self.ended_at())
        .bind(&self.source_gear_id)
        .bind(&self.origin)
        .bind(&self.device_name)
        .bind(self.elevation_loss)
        .fetch_one(db)
        .await
        .map_err(overlap_error)?;
        Ok(id)
    }
}

/// The exclusion constraint fired although [`find_clash`] found nothing:
/// only possible without [`lock_user`].
fn overlap_error(err: sqlx::Error) -> ApiError {
    match &err {
        sqlx::Error::Database(db) if db.constraint() == Some("activity_no_overlap") => {
            ApiError::conflict("activity_overlap")
        }
        _ => err.into(),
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

/// How a new or changed activity relates to the user's other activities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Clash {
    /// Nothing overlaps.
    None,
    /// The same ride is already there: the same source and external id, or
    /// the only overlapping activity is nearly identical.
    Duplicate(Uuid),
    /// Overlaps these activities without being the same ride.
    Overlap(Vec<Uuid>),
}

/// Whether two rides are the same one, recorded twice: their intervals
/// share at least [`SAME_RIDE_MIN_OVERLAP`] and their distances are close.
pub fn same_ride(
    a: (OffsetDateTime, OffsetDateTime, i64),
    b: (OffsetDateTime, OffsetDateTime, i64),
) -> bool {
    let intersection = (a.1.min(b.1) - a.0.max(b.0)).as_seconds_f64();
    let union = (a.1.max(b.1) - a.0.min(b.0)).as_seconds_f64();
    let time_ok = union <= 0.0 || intersection / union >= SAME_RIDE_MIN_OVERLAP;
    let diff = (a.2 - b.2).abs();
    let allowed = saturating_i64(a.2.max(b.2) as f64 * SAME_RIDE_MAX_DISTANCE_DIFF)
        .max(SAME_RIDE_MAX_DISTANCE_DIFF_M);
    time_ok && diff <= allowed
}

/// Finds what `new` clashes with. `except` leaves out the activity being
/// edited. Run [`lock_user`] first so the answer holds until the insert.
pub async fn find_clash(
    db: &mut PgConnection,
    user_id: Uuid,
    new: &NewActivity,
    except: Option<Uuid>,
) -> Result<Clash, ApiError> {
    if let Some(external_id) = &new.external_id {
        let same: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM activity
             WHERE user_id = $1 AND source = $2 AND external_id = $3
               AND ($4::uuid IS NULL OR id <> $4)",
        )
        .bind(user_id)
        .bind(new.source.as_str())
        .bind(external_id)
        .bind(except)
        .fetch_optional(&mut *db)
        .await?;
        if let Some(id) = same {
            return Ok(Clash::Duplicate(id));
        }
    }
    let end = new.ended_at();
    // A ride without duration still must not sit inside another one.
    let overlapping: Vec<(Uuid, OffsetDateTime, OffsetDateTime, i64)> = sqlx::query_as(
        "SELECT id, started_at, ended_at, distance FROM activity
         WHERE user_id = $1 AND ($4::uuid IS NULL OR id <> $4)
           AND tstzrange(started_at, ended_at) && tstzrange($2, $3, '[]')
           AND NOT (ended_at = $2 AND started_at < $2)
           AND NOT (started_at = $3 AND $2 < $3)
         ORDER BY started_at",
    )
    .bind(user_id)
    .bind(new.started_at)
    .bind(end)
    .bind(except)
    .fetch_all(&mut *db)
    .await?;
    Ok(match overlapping.as_slice() {
        [] => Clash::None,
        [(id, start, stop, distance)]
            if same_ride(
                (*start, *stop, *distance),
                (new.started_at, end, new.distance),
            ) =>
        {
            Clash::Duplicate(*id)
        }
        all => Clash::Overlap(all.iter().map(|(id, ..)| *id).collect()),
    })
}

/// Deletes activities of the user, e.g. those a new one replaces.
pub async fn delete_activities(
    db: &mut PgConnection,
    user_id: Uuid,
    ids: &[Uuid],
) -> Result<(), ApiError> {
    crate::integrations::sync::dismiss(&mut *db, user_id, ids).await?;
    sqlx::query("DELETE FROM activity WHERE user_id = $1 AND id = ANY ($2)")
        .bind(user_id)
        .bind(ids)
        .execute(db)
        .await?;
    Ok(())
}

impl Clash {
    /// The `409` for a clash of a single activity, naming what it clashes with.
    fn into_error(self) -> Option<ApiError> {
        match self {
            Self::None => None,
            Self::Duplicate(id) => Some(ApiError::conflicting("duplicate_activity", vec![id])),
            Self::Overlap(ids) => Some(ApiError::conflicting("activity_overlap", ids)),
        }
    }

    pub fn ids(&self) -> Vec<Uuid> {
        match self {
            Self::None => Vec::new(),
            Self::Duplicate(id) => vec![*id],
            Self::Overlap(ids) => ids.clone(),
        }
    }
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
        None => default_bike(&mut tx, auth.user_id).await?,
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
    check_bike(&mut tx, auth.user_id, new.bike_id).await?;
    lock_user(&mut tx, auth.user_id).await?;
    let clash = find_clash(&mut tx, auth.user_id, &new, None).await?;
    if req.replace_overlapping {
        delete_activities(&mut tx, auth.user_id, &clash.ids()).await?;
    } else if let Some(err) = clash.into_error() {
        return Err(err);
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
    lock_user(&mut tx, auth.user_id).await?;
    let stored = load_activity(&mut tx, auth.user_id, id).await?;
    let new = NewActivity {
        bike_id: req.bike_id.unwrap_or(stored.bike_id),
        r#type: req.r#type.unwrap_or(stored.r#type),
        name: req.name.unwrap_or(stored.name),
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
        external_id: stored.external_id,
        source_gear_id: None,
        origin: None,
        device_name: None,
    }
    .validated()?;
    if req.bike_id.is_some() {
        check_bike(&mut tx, auth.user_id, new.bike_id).await?;
    }
    let times_changed =
        new.started_at != stored.started_at.0 || new.elapsed_time != stored.elapsed_time;
    if times_changed
        && let Some(err) = find_clash(&mut tx, auth.user_id, &new, Some(id))
            .await?
            .into_error()
    {
        return Err(err);
    }
    sqlx::query(
        "UPDATE activity
         SET bike_id = $2, type = $3, name = $4, started_at = $5, distance = $6,
             moving_time = $7, elevation_gain = $8, start_lat = $9, start_lon = $10,
             ended_at = $11, elevation_loss = $12
         WHERE id = $1",
    )
    .bind(id)
    .bind(new.bike_id)
    .bind(new.r#type.as_str())
    .bind(&new.name)
    .bind(new.started_at)
    .bind(new.distance)
    .bind(new.moving_time)
    .bind(new.elevation_gain)
    .bind(new.start.map(|p| p.lat))
    .bind(new.start.map(|p| p.lon))
    .bind(new.ended_at())
    .bind(new.elevation_loss)
    .execute(&mut *tx)
    .await
    .map_err(overlap_error)?;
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
    let mut tx = state.db.begin().await?;
    crate::integrations::sync::dismiss(&mut tx, auth.user_id, &[id]).await?;
    let deleted = sqlx::query("DELETE FROM activity WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if deleted == 0 {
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

    #[test]
    fn same_ride_needs_close_times_and_distances() {
        use time::{Duration, macros::datetime};
        let t = datetime!(2027-03-01 10:00 UTC);
        let ride = |start_min: i64, minutes: i64, metres| {
            let start = t + Duration::minutes(start_min);
            (start, start + Duration::minutes(minutes), metres)
        };
        assert!(same_ride(ride(0, 60, 20_000), ride(1, 60, 20_400)));
        assert!(same_ride(ride(0, 60, 20_000), ride(0, 58, 19_500)));
        // Too far apart in time or distance.
        assert!(!same_ride(ride(0, 60, 20_000), ride(10, 60, 20_000)));
        assert!(!same_ride(ride(0, 60, 20_000), ride(0, 60, 25_000)));
        // Short rides: 200 m slack.
        assert!(same_ride(ride(0, 10, 1_000), ride(0, 10, 1_150)));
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
