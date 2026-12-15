//! Reading rides from Intervals.icu in the background.
//!
//! A [`IntervalsSync`] job reads the athlete's gear and activity list and stores the
//! rides by the usual overlap rule: duplicates are skipped, overlaps parked
//! in `/v1/activity-conflicts`. Rides Intervals already gave us are updated
//! in place. A full sync reads everything from the chosen start; the
//! periodic [`SyncDue`] job queues incremental ones, which reread a few days
//! before the last sync so late uploads and edits are seen.
//!
//! The bike follows the gear mapping (`bike_profile.intervals_gear_id`):
//! mapped gear → that bike, no gear → the connection's `without_gear` bike,
//! unmapped gear → no bike until the user maps it. A ride the user moved to
//! another bike by hand keeps it.

use std::{collections::HashMap, sync::Arc};

use riverqueue::{Job, JobArgs, WorkContext, WorkOutcome, Worker, WorkerTimeout};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool, types::Json as SqlJson};
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use super::{
    Intervals,
    client::{self, Activity, Credentials, Gear},
};
use crate::{
    activities::{self, ActivityType, Clash, NewActivity, Source},
    conflicts,
    fields::MAX_NAME_LEN,
};

/// Queue of the Intervals jobs: network-bound, apart from the CPU-heavy
/// imports.
pub const QUEUE: &str = "intervals";

/// How often each active connection is synced without webhooks.
pub const SYNC_EVERY: Duration = Duration::hours(6);

/// An incremental sync rereads this far before the last one.
const OVERLAP: Duration = Duration::days(3);

/// Job: sync one user's rides from Intervals.icu.
#[derive(Debug, Clone, Serialize, Deserialize, JobArgs)]
#[river(
    kind = "intervals_sync",
    queue = "intervals",
    max_attempts = 5,
    // One waiting per user and minute: bursts of webhooks fold into one
    // sync, while an event during a running sync still gets one of its own.
    unique(
        by_args,
        by_period = "1m",
        by_state(available, pending, retryable, running, scheduled)
    )
)]
pub struct IntervalsSync {
    pub user_id: Uuid,
    /// Everything from the connection's `history_from`, not just recent days.
    pub full: bool,
}

/// Job: queue an incremental [`IntervalsSync`] for every connection that is due.
#[derive(Debug, Clone, Serialize, Deserialize, JobArgs)]
#[river(kind = "intervals_sync_due", queue = "intervals")]
pub struct SyncDue {}

pub struct SyncWorker {
    pub db: PgPool,
    pub intervals: Arc<Intervals>,
}

pub struct SyncDueWorker {
    pub db: PgPool,
}

/// What one sync did, for the log and tests.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub created: usize,
    pub updated: usize,
    pub duplicates: usize,
    pub conflicts: usize,
    pub withheld: usize,
    pub not_rides: usize,
    pub invalid: usize,
}

impl Worker<IntervalsSync> for SyncWorker {
    type Error = anyhow::Error;

    fn timeout(&self, _job: &Job<IntervalsSync>) -> WorkerTimeout {
        WorkerTimeout::After(std::time::Duration::from_secs(10 * 60))
    }

    async fn work(
        &self,
        _context: WorkContext,
        job: Job<IntervalsSync>,
    ) -> anyhow::Result<WorkOutcome> {
        let IntervalsSync { user_id, full } = job.args;
        let err = match sync(&self.db, &self.intervals, user_id, full).await {
            Ok(Some(report)) => {
                tracing::info!(%user_id, full, ?report, "Intervals.icu sync done");
                return Ok(WorkOutcome::Complete);
            }
            Ok(None) => return Ok(WorkOutcome::Complete),
            Err(err) => err,
        };
        match err.downcast_ref::<client::Error>() {
            Some(client::Error::RateLimited(secs)) => Ok(WorkOutcome::Snooze(
                std::time::Duration::from_secs((*secs).max(1)),
            )),
            Some(client::Error::Unauthorized) => {
                // Revoked at Intervals: nothing to retry until the user relinks.
                sqlx::query(
                    "UPDATE intervals_connection SET sync_error = 'unauthorized' WHERE user_id = $1",
                )
                .bind(user_id)
                .execute(&self.db)
                .await?;
                Ok(WorkOutcome::Complete)
            }
            _ => Err(err),
        }
    }
}

impl Worker<SyncDue> for SyncDueWorker {
    type Error = anyhow::Error;

    async fn work(&self, context: WorkContext, _job: Job<SyncDue>) -> anyhow::Result<WorkOutcome> {
        let due: Vec<Uuid> = sqlx::query_scalar(
            "SELECT user_id FROM intervals_connection
             WHERE status = 'active' AND sync_error IS NULL
               AND (synced_at IS NULL OR synced_at < now() - $1::interval)",
        )
        .bind(format!("{} seconds", SYNC_EVERY.whole_seconds()))
        .fetch_all(&self.db)
        .await?;
        let client = context
            .client()
            .ok_or_else(|| anyhow::anyhow!("job context without client"))?;
        for user_id in due {
            client
                .insert(IntervalsSync {
                    user_id,
                    full: false,
                })
                .await?;
        }
        Ok(WorkOutcome::Complete)
    }
}

/// [`ApiError`](crate::error::ApiError) of the shared activity helpers, as
/// a job error.
fn api(err: crate::error::ApiError) -> anyhow::Error {
    anyhow::anyhow!("{err:?}")
}

struct ConnectionState {
    status: String,
    history_from: Option<time::Date>,
    without_gear_bike_id: Option<Uuid>,
    synced_at: Option<OffsetDateTime>,
}

/// Syncs one user. `None` if not linked (any more).
pub async fn sync(
    db: &PgPool,
    intervals: &Intervals,
    user_id: Uuid,
    full: bool,
) -> anyhow::Result<Option<Report>> {
    let Some(cipher) = &intervals.cipher else {
        return Ok(None);
    };
    let started = OffsetDateTime::now_utc();
    let mut conn = db.acquire().await?;
    let Some(linked) = super::linked(&mut conn, cipher, user_id).await? else {
        return Ok(None);
    };
    let state: ConnectionState = {
        let (status, history_from, without_gear_bike_id, synced_at) = sqlx::query_as(
            "SELECT status, history_from, without_gear_bike_id, synced_at
             FROM intervals_connection WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_one(&mut *conn)
        .await?;
        ConnectionState {
            status,
            history_from,
            without_gear_bike_id,
            synced_at,
        }
    };
    drop(conn);

    let creds = &linked.credentials;
    let gear = intervals.client.gear(creds, &linked.athlete_id).await?;
    store_gear(db, user_id, &gear).await?;
    if state.status != "active" {
        // Waiting for the mapping: only the gear is needed.
        return Ok(Some(Report::default()));
    }

    let from = match (full, state.synced_at) {
        (false, Some(last)) => Some((last - OVERLAP).date()),
        _ => state.history_from,
    };
    let mut list = fetch(intervals, creds, &linked.athlete_id, from).await?;
    // Oldest first, as a person would have recorded them.
    list.sort_by(|a, b| a.start_date.cmp(&b.start_date));

    let mut tx = db.begin().await?;
    activities::lock_user(&mut tx, user_id).await.map_err(api)?;
    let mapping = gear_mapping(&mut tx, user_id).await?;
    let dismissed: std::collections::HashSet<String> =
        sqlx::query_scalar("SELECT activity_id FROM intervals_dismissed WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .collect();
    let mut report = Report::default();
    for activity in &list {
        if dismissed.contains(&activity.id) {
            continue;
        }
        store(
            &mut tx,
            user_id,
            activity,
            &mapping,
            state.without_gear_bike_id,
            &mut report,
        )
        .await?;
    }
    sqlx::query(
        "UPDATE intervals_connection SET synced_at = $2, sync_error = NULL WHERE user_id = $1",
    )
    .bind(user_id)
    .bind(started)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(report))
}

/// The activity list from `from` (a UTC day; everything if `None`) until
/// tomorrow. Intervals filters by the athlete's local date, so a day of
/// margin on both ends covers every time zone.
async fn fetch(
    intervals: &Intervals,
    creds: &Credentials,
    athlete_id: &str,
    from: Option<time::Date>,
) -> Result<Vec<Activity>, client::Error> {
    let today = OffsetDateTime::now_utc().date();
    let oldest = from
        .map(|d| d - Duration::days(1))
        .unwrap_or(time::macros::date!(1970 - 01 - 01));
    let newest = today + Duration::days(1);
    intervals
        .client
        .activities(creds, athlete_id, &oldest.to_string(), &newest.to_string())
        .await
}

pub(super) async fn store_gear(
    db: &PgPool,
    user_id: Uuid,
    gear: &[Gear],
) -> Result<(), sqlx::Error> {
    let bikes: Vec<&Gear> = gear.iter().filter(|g| g.is_bike()).collect();
    sqlx::query("UPDATE intervals_connection SET gear = $2 WHERE user_id = $1")
        .bind(user_id)
        .bind(SqlJson(bikes))
        .execute(db)
        .await?;
    Ok(())
}

/// Intervals gear id → app bike.
pub(super) async fn gear_mapping(
    db: &mut PgConnection,
    user_id: Uuid,
) -> Result<HashMap<String, Uuid>, sqlx::Error> {
    let rows: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT bp.intervals_gear_id, c.id
         FROM component c JOIN bike_profile bp ON bp.component_id = c.id
         WHERE c.user_id = $1 AND bp.intervals_gear_id IS NOT NULL",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Our activity type for an Intervals type; `None` for other sports.
pub fn ride_type(kind: &str, trainer: bool) -> Option<ActivityType> {
    let t = match kind {
        "VirtualRide" => ActivityType::VirtualRide,
        "Ride" | "TrackRide" | "Cyclocross" | "Velomobile" | "Handcycle" => ActivityType::Ride,
        "GravelRide" => ActivityType::GravelRide,
        "MountainBikeRide" => ActivityType::MtbRide,
        "EBikeRide" => ActivityType::EBikeRide,
        "EMountainBikeRide" => ActivityType::EMtbRide,
        _ => return None,
    };
    // On a trainer nothing but the drivetrain wears.
    Some(if trainer {
        ActivityType::VirtualRide
    } else {
        t
    })
}

/// The bike a ride with this gear goes to.
fn bike_for(
    gear_id: Option<&str>,
    mapping: &HashMap<String, Uuid>,
    without_gear: Option<Uuid>,
) -> Option<Uuid> {
    match gear_id {
        Some(g) => mapping.get(g).copied(),
        None => without_gear,
    }
}

/// Stores or updates one activity of the list.
async fn store(
    db: &mut PgConnection,
    user_id: Uuid,
    a: &Activity,
    mapping: &HashMap<String, Uuid>,
    without_gear: Option<Uuid>,
    report: &mut Report,
) -> anyhow::Result<()> {
    if a.is_withheld() {
        sqlx::query(
            "INSERT INTO intervals_withheld (user_id, activity_id, source, started_on)
             VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(&a.id)
        .bind(&a.source)
        .bind(local_day(a))
        .execute(&mut *db)
        .await?;
        report.withheld += 1;
        return Ok(());
    }
    let Some(r#type) = a
        .kind
        .as_deref()
        .and_then(|k| ride_type(k, a.trainer.unwrap_or(false)))
    else {
        report.not_rides += 1;
        return Ok(());
    };
    let Some(started_at) = a
        .start_date
        .as_deref()
        .and_then(|s| OffsetDateTime::parse(s, &Rfc3339).ok())
    else {
        report.invalid += 1;
        return Ok(());
    };
    let gear_id = a.gear.as_ref().map(|g| g.id.clone());
    let moving_time = a.moving_time.unwrap_or(0).max(0);
    let new = NewActivity {
        bike_id: bike_for(gear_id.as_deref(), mapping, without_gear),
        r#type,
        name: a
            .name
            .as_deref()
            .map(|n| n.trim().chars().take(MAX_NAME_LEN).collect()),
        started_at,
        distance: a.distance.unwrap_or(0.0).round() as i64,
        moving_time,
        elapsed_time: a.elapsed_time.unwrap_or(moving_time).max(moving_time),
        elevation: a.total_elevation_gain.map(|e| e.round().max(0.0) as i64),
        start: None,
        source: Source::Intervals,
        external_id: Some(a.id.clone()),
        source_gear_id: gear_id,
        origin: a.source.clone(),
        device_name: a
            .device_name
            .as_deref()
            .map(|d| d.trim().chars().take(MAX_NAME_LEN).collect()),
    };
    let Ok(new) = new.validated() else {
        report.invalid += 1;
        return Ok(());
    };

    let existing: Option<(Uuid, Option<Uuid>, Option<String>)> = sqlx::query_as(
        "SELECT id, bike_id, source_gear_id FROM activity
         WHERE user_id = $1 AND source = 'intervals' AND external_id = $2",
    )
    .bind(user_id)
    .bind(&a.id)
    .fetch_optional(&mut *db)
    .await?;
    if let Some((id, bike_id, old_gear)) = existing {
        update(
            db,
            user_id,
            id,
            bike_id,
            old_gear,
            &new,
            mapping,
            without_gear,
        )
        .await?;
        report.updated += 1;
        return Ok(());
    }

    match activities::find_clash(db, user_id, &new, None)
        .await
        .map_err(api)?
    {
        Clash::Duplicate(_) => report.duplicates += 1,
        Clash::Overlap(_) => {
            conflicts::park(db, user_id, &new).await.map_err(api)?;
            report.conflicts += 1;
        }
        Clash::None => {
            new.insert(db, user_id).await.map_err(api)?;
            conflicts::forget(db, user_id, &new).await.map_err(api)?;
            report.created += 1;
        }
    }
    Ok(())
}

/// Brings a ride we have up to date with Intervals. The bike changes only
/// if the gear did and the ride is still where the old gear put it; times
/// change only if they still fit between the user's other activities.
#[allow(clippy::too_many_arguments)]
async fn update(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    bike_id: Option<Uuid>,
    old_gear: Option<String>,
    new: &NewActivity,
    mapping: &HashMap<String, Uuid>,
    without_gear: Option<Uuid>,
) -> anyhow::Result<()> {
    let bike = if old_gear != new.source_gear_id
        && bike_id == bike_for(old_gear.as_deref(), mapping, without_gear)
    {
        new.bike_id
    } else {
        bike_id
    };
    let times_fit = matches!(
        activities::find_clash(db, user_id, new, Some(id))
            .await
            .map_err(api)?,
        Clash::None
    );
    sqlx::query(
        "UPDATE activity
         SET bike_id = $2, type = $3, name = $4, distance = $5, moving_time = $6,
             elevation = $7, source_gear_id = $8, origin = $12, device_name = $13,
             started_at = CASE WHEN $9 THEN $10 ELSE started_at END,
             ended_at = CASE WHEN $9 THEN $11 ELSE ended_at END
         WHERE id = $1",
    )
    .bind(id)
    .bind(bike)
    .bind(new.r#type.as_str())
    .bind(&new.name)
    .bind(new.distance)
    .bind(new.moving_time as i32)
    .bind(new.elevation.map(|e| e as i32))
    .bind(&new.source_gear_id)
    .bind(times_fit)
    .bind(new.started_at)
    .bind(new.ended_at())
    .bind(&new.origin)
    .bind(&new.device_name)
    .execute(db)
    .await?;
    Ok(())
}

fn local_day(a: &Activity) -> Option<time::Date> {
    a.start_date
        .as_deref()
        .and_then(|s| s.get(..10))
        .and_then(|d| {
            time::Date::parse(d, time::macros::format_description!("[year]-[month]-[day]")).ok()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ride_types() {
        assert_eq!(ride_type("Ride", false), Some(ActivityType::Ride));
        assert_eq!(ride_type("Ride", true), Some(ActivityType::VirtualRide));
        assert_eq!(
            ride_type("VirtualRide", false),
            Some(ActivityType::VirtualRide)
        );
        assert_eq!(
            ride_type("GravelRide", false),
            Some(ActivityType::GravelRide)
        );
        assert_eq!(
            ride_type("MountainBikeRide", false),
            Some(ActivityType::MtbRide)
        );
        assert_eq!(
            ride_type("EMountainBikeRide", false),
            Some(ActivityType::EMtbRide)
        );
        assert_eq!(ride_type("Run", false), None);
        assert_eq!(ride_type("Run", true), None);
    }
}
