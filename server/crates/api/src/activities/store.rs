//! Loading and changing activities in the database.

use std::slice;

use domain::{
    activity::{ActivityType, Provider, Source},
    ride::RideSpan,
    timestamp::Timestamp,
};
use serde::{Deserialize, Serialize};
use sqlx::{
    Arguments, AssertSqlSafe, PgConnection, PgExecutor,
    postgres::{PgArguments, PgBindIterExt},
};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    bikes::store::check_bike,
    error::ApiError,
    fields::{self, MAX_NAME_LEN},
};

const MAX_MOVING_TIME: i64 = 3_600_000;
const MAX_DISTANCE: i64 = 100_000_000;
const MAX_ELEVATION: i64 = 1_000_000;

/// The type of a ride read from a file.
pub fn file_type(t: import::RideType) -> ActivityType {
    use import::RideType as R;
    match t {
        R::Ride => ActivityType::Ride,
        R::GravelRide => ActivityType::GravelRide,
        R::MtbRide => ActivityType::MtbRide,
        R::EBikeRide => ActivityType::EBikeRide,
        R::EMtbRide => ActivityType::EMtbRide,
        R::VirtualRide => ActivityType::VirtualRide,
    }
}

/// The source of a ride read from a file of this format.
pub fn file_source(f: import::Format) -> Source {
    match f {
        import::Format::Fit => Source::Fit,
        import::Format::Gpx => Source::Gpx,
        import::Format::Tcx => Source::Tcx,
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
pub(super) struct ActivityRow {
    id: Uuid,
    bike_id: Option<Uuid>,
    r#type: ActivityType,
    name: Option<String>,
    started_at: OffsetDateTime,
    ended_at: OffsetDateTime,
    distance: i64,
    moving_time: i32,
    elevation_gain: Option<i32>,
    elevation_loss: Option<i32>,
    start_lat: Option<f64>,
    start_lon: Option<f64>,
    source: Source,
    external_id: Option<String>,
    origin: Option<String>,
    device_name: Option<String>,
    created_at: OffsetDateTime,
}

impl ActivityRow {
    pub(super) fn into_activity(self) -> Activity {
        Activity {
            id: self.id,
            bike_id: self.bike_id,
            r#type: self.r#type,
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
            source: self.source,
            external_id: self.external_id,
            origin: self.origin,
            device_name: self.device_name,
            created_at: self.created_at.into(),
        }
    }
}

pub(super) const ACTIVITY_COLUMNS: &str = "a.id, a.bike_id, a.type, a.name, a.started_at, a.ended_at, a.distance, \
     a.moving_time, a.elevation_gain, a.elevation_loss, a.start_lat, a.start_lon, a.source, a.external_id, a.origin, a.device_name, a.created_at";

pub async fn load(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<Activity, ApiError> {
    let row: ActivityRow = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {ACTIVITY_COLUMNS} FROM activity a WHERE a.user_id = $1 AND a.id = $2"
    )))
    .bind(user_id)
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or_else(ApiError::not_found)?;
    Ok(row.into_activity())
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
        // Requests are held to these years already, files are not.
        if !Timestamp::is_plausible(self.started_at) {
            return Err(ApiError::invalid("invalid_started_at"));
        }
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

    pub fn span(&self) -> RideSpan {
        RideSpan {
            started_at: self.started_at,
            ended_at: self.ended_at(),
            distance: self.distance,
        }
    }

    /// Inserts the activity and returns its id. Run [`lock_user`] and
    /// [`find_clash`] in the same transaction first.
    pub async fn insert(&self, db: &mut PgConnection, user_id: Uuid) -> Result<Uuid, ApiError> {
        let values = column_values(user_id, slice::from_ref(self))?;
        sqlx::query_scalar_with(
            AssertSqlSafe(format!("{} RETURNING id", insert_sql())),
            values,
        )
        .fetch_one(db)
        .await
        .map_err(overlap_error)
    }
}

/// Inserts many activities at once. Run [`lock_user`] and compare them with
/// a [`Timeline`](super::timeline::Timeline) in the same transaction first.
pub async fn insert_all(
    db: &mut PgConnection,
    user_id: Uuid,
    new: &[NewActivity],
) -> Result<(), ApiError> {
    if new.is_empty() {
        return Ok(());
    }
    sqlx::query_with(AssertSqlSafe(insert_sql()), column_values(user_id, new)?)
        .execute(db)
        .await
        .map_err(overlap_error)?;
    Ok(())
}

fn insert_sql() -> String {
    format!("INSERT INTO activity (user_id, {NEW_COLUMNS}) {SELECT_NEW}")
}

/// The columns of a [`NewActivity`], the same in `activity` and
/// `activity_conflict`, in the order of [`column_values`].
pub(super) const NEW_COLUMNS: &str = "bike_id, type, name, started_at, ended_at, distance, \
     moving_time, elevation_gain, elevation_loss, start_lat, start_lon, source, external_id, \
     source_gear_id, origin, device_name";

/// One row per activity of [`column_values`]: the user and [`NEW_COLUMNS`].
pub(super) const SELECT_NEW: &str = "SELECT $1, new.* FROM unnest(
         $2::uuid[], $3::text[], $4::text[], $5::timestamptz[], $6::timestamptz[], $7::bigint[],
         $8::bigint[], $9::bigint[], $10::bigint[], $11::float8[], $12::float8[], $13::text[],
         $14::text[], $15::text[], $16::text[], $17::text[]
     ) AS new";

/// The parameters of [`SELECT_NEW`]: the user, then one array per column.
pub(super) fn column_values(
    user_id: Uuid,
    new: &[NewActivity],
) -> Result<PgArguments, sqlx::Error> {
    let mut values = PgArguments::default();
    values
        .add(user_id)
        .and_then(|()| values.add(new.iter().map(|a| a.bike_id).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.r#type.as_str()).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.name.as_deref()).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.started_at).bind_iter()))
        .and_then(|()| values.add(new.iter().map(NewActivity::ended_at).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.distance).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.moving_time).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.elevation_gain).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.elevation_loss).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.start.map(|p| p.lat)).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.start.map(|p| p.lon)).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.source.as_str()).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.external_id.as_deref()).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.source_gear_id.as_deref()).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.origin.as_deref()).bind_iter()))
        .and_then(|()| values.add(new.iter().map(|a| a.device_name.as_deref()).bind_iter()))
        .map_err(sqlx::Error::Encode)?;
    Ok(values)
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

/// SQL: whether the activity `a` overlaps the time from `start` to `end`.
/// Rides that only touch do not, but one without duration must not sit
/// inside another one or at its start.
pub(super) fn overlaps_sql(start: &str, end: &str) -> String {
    format!(
        "tstzrange(a.started_at, a.ended_at) && tstzrange({start}, {end}, '[]')
         AND NOT (a.ended_at = {start} AND a.started_at < {start})
         AND NOT (a.started_at = {end} AND {start} < {end})"
    )
}

/// An activity whose time span overlaps another one's.
#[derive(sqlx::FromRow)]
struct Overlapping {
    id: Uuid,
    #[sqlx(flatten)]
    span: RideSpan,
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
        .bind(new.source)
        .bind(external_id)
        .bind(except)
        .fetch_optional(&mut *db)
        .await?;
        if let Some(id) = same {
            return Ok(Clash::Duplicate(id));
        }
    }
    let span = new.span();
    let overlapping: Vec<Overlapping> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT a.id, a.started_at, a.ended_at, a.distance FROM activity a
         WHERE a.user_id = $1 AND ($4::uuid IS NULL OR a.id <> $4) AND {}
         ORDER BY a.started_at",
        overlaps_sql("$2", "$3")
    )))
    .bind(user_id)
    .bind(span.started_at)
    .bind(span.ended_at)
    .bind(except)
    .fetch_all(&mut *db)
    .await?;
    Ok(match overlapping.as_slice() {
        [] => Clash::None,
        [other] if other.span.same_ride(span) => Clash::Duplicate(other.id),
        all => Clash::Overlap(all.iter().map(|other| other.id).collect()),
    })
}

/// Remembers the provider rides among `ids` as thrown away, so a sync does
/// not bring them back. Run before deleting them.
async fn dismiss(db: &mut PgConnection, user_id: Uuid, ids: &[Uuid]) -> Result<(), ApiError> {
    let providers: Vec<&str> = Provider::ALL.iter().map(|p| p.as_str()).collect();
    sqlx::query(
        "INSERT INTO integration_dismissed (user_id, provider, external_id)
         SELECT user_id, source, external_id FROM activity
         WHERE user_id = $1 AND id = ANY ($2) AND source = ANY ($3)
         ON CONFLICT DO NOTHING",
    )
    .bind(user_id)
    .bind(ids)
    .bind(&providers)
    .execute(db)
    .await?;
    Ok(())
}

/// Remembers one ride of `source` as thrown away, like `dismiss`. Rides
/// that no provider sends need no such mark.
pub async fn dismiss_external(
    db: &mut PgConnection,
    user_id: Uuid,
    source: Source,
    external_id: &str,
) -> Result<(), ApiError> {
    let Some(provider) = Provider::of_source(source) else {
        return Ok(());
    };
    sqlx::query(
        "INSERT INTO integration_dismissed (user_id, provider, external_id)
         VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(user_id)
    .bind(provider)
    .bind(external_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Deletes activities of the user, e.g. those a new one replaces. Returns
/// how many there were.
pub async fn delete(db: &mut PgConnection, user_id: Uuid, ids: &[Uuid]) -> Result<u64, ApiError> {
    dismiss(&mut *db, user_id, ids).await?;
    let deleted = sqlx::query("DELETE FROM activity WHERE user_id = $1 AND id = ANY ($2)")
        .bind(user_id)
        .bind(ids)
        .execute(db)
        .await?
        .rows_affected();
    Ok(deleted)
}

/// Which activities to list; the default is all.
#[derive(Debug, Default, Clone, Copy)]
pub struct ActivityFilter {
    pub bike_id: Option<Uuid>,
    /// Only those without a bike.
    pub unassigned: bool,
    /// Started at or after this time.
    pub from: Option<OffsetDateTime>,
    /// Started before this time.
    pub to: Option<OffsetDateTime>,
}

/// The user's activities, newest first, those after `after` (start time and
/// id), at most `limit`.
pub async fn list(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    filter: ActivityFilter,
    after: Option<(OffsetDateTime, Uuid)>,
    limit: i64,
) -> Result<Vec<Activity>, ApiError> {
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
    .bind(user_id)
    .bind(filter.bike_id)
    .bind(filter.unassigned)
    .bind(filter.from)
    .bind(filter.to)
    .bind(after.map(|(at, _)| at))
    .bind(after.map(|(_, id)| id))
    .bind(limit)
    .fetch_all(db)
    .await?;

    Ok(rows.into_iter().map(ActivityRow::into_activity).collect())
}

/// Stores a new activity. Where it clashes with others, `replace` deletes
/// them; without it the clash is a `409`.
pub async fn create(
    db: &mut PgConnection,
    user_id: Uuid,
    new: &NewActivity,
    replace: bool,
) -> Result<Activity, ApiError> {
    check_bike(&mut *db, user_id, new.bike_id).await?;
    lock_user(&mut *db, user_id).await?;
    let clash = find_clash(&mut *db, user_id, new, None).await?;
    if replace {
        delete(&mut *db, user_id, &clash.ids()).await?;
    } else if let Some(err) = clash.into_error() {
        return Err(err);
    }
    let id = new.insert(&mut *db, user_id).await?;
    load(db, user_id, id).await
}

/// Changes the activity `stored` to `new`. Run [`lock_user`] before loading
/// it.
pub async fn update(
    db: &mut PgConnection,
    user_id: Uuid,
    stored: &Activity,
    new: &NewActivity,
) -> Result<Activity, ApiError> {
    let id = stored.id;
    let times_changed =
        new.started_at != stored.started_at.0 || new.elapsed_time != stored.elapsed_time;
    if times_changed
        && let Some(err) = find_clash(&mut *db, user_id, new, Some(id))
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
    .bind(new.r#type)
    .bind(&new.name)
    .bind(new.started_at)
    .bind(new.distance)
    .bind(new.moving_time)
    .bind(new.elevation_gain)
    .bind(new.start.map(|p| p.lat))
    .bind(new.start.map(|p| p.lon))
    .bind(new.ended_at())
    .bind(new.elevation_loss)
    .execute(&mut *db)
    .await
    .map_err(overlap_error)?;
    load(db, user_id, id).await
}

/// The ride a provider gave us under `external_id`: its id, bike and gear.
pub async fn find_external(
    db: &mut PgConnection,
    user_id: Uuid,
    source: Source,
    external_id: Option<&str>,
) -> Result<Option<(Uuid, Option<Uuid>, Option<String>)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, bike_id, source_gear_id FROM activity
         WHERE user_id = $1 AND source = $2 AND external_id = $3",
    )
    .bind(user_id)
    .bind(source)
    .bind(external_id)
    .fetch_optional(db)
    .await
}

/// Brings a ride up to date with its provider, times only if `with_times`.
pub async fn refresh(
    db: &mut PgConnection,
    id: Uuid,
    bike_id: Option<Uuid>,
    new: &NewActivity,
    with_times: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE activity
         SET bike_id = $2, type = $3, name = $4, distance = $5, moving_time = $6,
             elevation_gain = $7, source_gear_id = $8, origin = $12, device_name = $13,
             elevation_loss = $14,
             started_at = CASE WHEN $9 THEN $10 ELSE started_at END,
             ended_at = CASE WHEN $9 THEN $11 ELSE ended_at END
         WHERE id = $1",
    )
    .bind(id)
    .bind(bike_id)
    .bind(new.r#type)
    .bind(&new.name)
    .bind(new.distance)
    .bind(new.moving_time)
    .bind(new.elevation_gain)
    .bind(&new.source_gear_id)
    .bind(with_times)
    .bind(new.started_at)
    .bind(new.ended_at())
    .bind(&new.origin)
    .bind(&new.device_name)
    .bind(new.elevation_loss)
    .execute(db)
    .await?;
    Ok(())
}
