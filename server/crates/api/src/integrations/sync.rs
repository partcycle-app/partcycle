//! Reading rides from linked accounts in the background, the same way for
//! every provider.
//!
//! An [`IntegrationSync`] job reads the account's bikes and rides through
//! the provider's [`Service`] and stores the rides by the usual overlap
//! rule: duplicates are skipped, overlaps parked in `/v1/activity-conflicts`.
//! Rides the provider already gave us are updated in place. A full sync
//! reads everything from the chosen start; the periodic [`SyncDue`] job
//! queues incremental ones, which reread a few days before the last sync so
//! late uploads and edits are seen.
//!
//! The bike follows the gear mapping (`bike_profile.<provider>_gear_id`):
//! mapped gear → that bike, no gear → the link's `without_gear` bike,
//! unmapped gear → no bike until the user maps it. A ride the user moved to
//! another bike by hand keeps it.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use riverqueue::{
    BoxError, Job, JobArgs, WorkCancelled, WorkContext, WorkOutcome, Worker, WorkerTimeout,
};
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, PgConnection, PgPool, types::Json as SqlJson};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

use super::{ConnectionStatus, Integrations, Provider, Service, UpstreamError, linked};
use crate::{
    activities::{self, Clash, NewActivity},
    conflicts,
    error::ApiError,
    notifications::{
        Notification, Notifier,
        activity_conflicts::{ActivityConflicts, ConflictItem},
    },
};

/// Queue of the sync jobs: network-bound, apart from the CPU-heavy imports.
pub const QUEUE: &str = "integrations";

/// How often each active link is synced without webhooks.
pub const SYNC_EVERY: Duration = Duration::hours(6);

/// An incremental sync rereads this far before the last one.
const OVERLAP: Duration = Duration::days(3);

/// A bike as the provider knows it, stored for the mapping screen.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteBike {
    pub id: String,
    pub name: Option<String>,
    pub retired: bool,
    /// Metres, as the provider counts them.
    pub distance: Option<f64>,
}

/// One entry of the provider's activity list, read for us.
#[derive(Debug, Clone)]
pub enum Remote {
    /// A ride: `bike_id` empty, `source`, `external_id` and
    /// `source_gear_id` set. Checked with [`NewActivity::validated`] here.
    Ride(NewActivity),
    /// The provider has it but may not pass it on (Intervals: rides it got
    /// from Strava).
    Withheld {
        id: String,
        /// Where the provider got it, e.g. `STRAVA`.
        origin: Option<String>,
        started_on: Option<Date>,
    },
    /// Another sport.
    NotRide,
    /// Missing or impossible values.
    Invalid,
}

/// Job: sync one user's rides from one provider.
#[derive(Debug, Clone, Serialize, Deserialize, JobArgs)]
#[river(
    kind = "integration_sync",
    queue = "integrations",
    max_attempts = 5,
    // One waiting per link and minute: bursts of webhooks fold into one
    // sync, while an event during a running sync still gets one of its own.
    unique(
        by_args,
        by_period = "1m",
        by_state(available, pending, retryable, running, scheduled)
    )
)]
pub struct IntegrationSync {
    pub provider: Provider,
    pub user_id: Uuid,
    /// Everything from the link's `history_from`, not just recent days.
    pub full: bool,
}

/// Job: queue an incremental [`IntegrationSync`] for every link that is due.
/// Periodic, so a failed run is not retried for long: the next one comes
/// within the hour.
#[derive(Debug, Clone, Serialize, Deserialize, JobArgs)]
#[river(
    kind = "integration_sync_due",
    queue = "integrations",
    max_attempts = 3
)]
pub struct SyncDue {}

pub struct SyncWorker {
    pub db: PgPool,
    pub integrations: Arc<Integrations>,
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

impl Worker<IntegrationSync> for SyncWorker {
    // Not anyhow: River must find WorkCancelled in it.
    type Error = BoxError;

    fn timeout(&self, _job: &Job<IntegrationSync>) -> WorkerTimeout {
        WorkerTimeout::After(std::time::Duration::from_mins(10))
    }

    async fn work(
        &self,
        context: WorkContext,
        job: Job<IntegrationSync>,
    ) -> Result<WorkOutcome, BoxError> {
        let IntegrationSync {
            provider,
            user_id,
            full,
        } = job.args;
        let jobs = context.client().ok_or("job context without client")?;
        // Rides are stored in one transaction at the end, so stopping
        // anywhere leaves nothing half done.
        let result = tokio::select! {
            result = sync(&self.db, jobs, &self.integrations, provider, user_id, full) => result,
            () = context.cancellation_token().cancelled() => return Err(WorkCancelled.into()),
        };
        let err = match result {
            Ok(Some(report)) => {
                tracing::info!(provider = provider.as_str(), %user_id, full, ?report, "sync done");
                return Ok(WorkOutcome::Complete);
            }
            Ok(None) => return Ok(WorkOutcome::Complete),
            Err(err) => err,
        };
        match err.downcast_ref::<UpstreamError>() {
            Some(UpstreamError::RateLimited(secs)) => Ok(WorkOutcome::Snooze(
                std::time::Duration::from_secs((*secs).max(1)),
            )),
            Some(UpstreamError::Unauthorized) => {
                // Revoked at the provider: nothing to retry until the user relinks.
                sqlx::query(
                    "UPDATE integration SET sync_error = 'unauthorized'
                     WHERE user_id = $1 AND provider = $2",
                )
                .bind(user_id)
                .bind(provider.as_str())
                .execute(&self.db)
                .await?;
                Ok(WorkOutcome::Complete)
            }
            _ => Err(err.into()),
        }
    }
}

impl Worker<SyncDue> for SyncDueWorker {
    type Error = anyhow::Error;

    async fn work(&self, context: WorkContext, _job: Job<SyncDue>) -> anyhow::Result<WorkOutcome> {
        let due: Vec<(String, Uuid)> = sqlx::query_as(
            "SELECT provider, user_id FROM integration
             WHERE status = 'active' AND sync_error IS NULL
               AND (synced_at IS NULL OR synced_at < now() - $1::interval)",
        )
        .bind(format!("{} seconds", SYNC_EVERY.whole_seconds()))
        .fetch_all(&self.db)
        .await?;
        let client = context
            .client()
            .ok_or_else(|| anyhow::anyhow!("job context without client"))?;
        for (provider, user_id) in due {
            let Some(provider) = Provider::from_source(&provider) else {
                continue;
            };
            client
                .insert(IntegrationSync {
                    provider,
                    user_id,
                    full: false,
                })
                .await?;
        }
        Ok(WorkOutcome::Complete)
    }
}

/// [`ApiError`] of the shared activity helpers, as a job error.
fn api(err: ApiError) -> anyhow::Error {
    anyhow::anyhow!("{err:?}")
}

/// Syncs one user's rides from `provider`. `None` if not linked (any more).
/// Rides it newly parks as conflicts come with an `activity_conflicts`
/// notification, inserted through `jobs`.
pub async fn sync(
    db: &PgPool,
    jobs: &riverqueue::Client,
    integrations: &Integrations,
    provider: Provider,
    user_id: Uuid,
    full: bool,
) -> anyhow::Result<Option<Report>> {
    match provider {
        Provider::Intervals => {
            sync_from(
                db,
                jobs,
                integrations,
                &integrations.intervals,
                provider,
                user_id,
                full,
            )
            .await
        }
    }
}

async fn sync_from(
    db: &PgPool,
    jobs: &riverqueue::Client,
    integrations: &Integrations,
    service: &impl Service,
    provider: Provider,
    user_id: Uuid,
    full: bool,
) -> anyhow::Result<Option<Report>> {
    let Some(cipher) = &integrations.cipher else {
        return Ok(None);
    };
    let started = OffsetDateTime::now_utc();
    let mut conn = db.acquire().await?;
    let Some(linked) = linked(&mut conn, cipher, provider, user_id).await? else {
        return Ok(None);
    };
    let (status, history_from, without_gear, synced_at): (
        ConnectionStatus,
        Option<Date>,
        Option<Uuid>,
        Option<OffsetDateTime>,
    ) = sqlx::query_as(
        "SELECT status, history_from, without_gear_bike_id, synced_at
         FROM integration WHERE user_id = $1 AND provider = $2",
    )
    .bind(user_id)
    .bind(provider.as_str())
    .fetch_one(&mut *conn)
    .await?;
    drop(conn);

    let gear = service.gear(&linked).await?;
    store_gear(db, provider, user_id, &gear).await?;
    if status != ConnectionStatus::Active {
        // Waiting for the mapping: only the gear is needed.
        return Ok(Some(Report::default()));
    }

    let from = match (full, synced_at) {
        (false, Some(last)) => Some((last - OVERLAP).date()),
        _ => history_from,
    };
    let list = service.activities(&linked, from).await?;

    let mut tx = db.begin().await?;
    activities::lock_user(&mut tx, user_id).await.map_err(api)?;
    let mapping = gear_mapping(&mut tx, provider, user_id).await?;
    let dismissed: HashSet<String> = sqlx::query_scalar(
        "SELECT external_id FROM integration_dismissed WHERE user_id = $1 AND provider = $2",
    )
    .bind(user_id)
    .bind(provider.as_str())
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let mut rides = Vec::with_capacity(list.len());
    let mut report = Report::default();
    for remote in list {
        match remote {
            Remote::Ride(ride) => {
                if ride
                    .external_id
                    .as_ref()
                    .is_some_and(|id| !dismissed.contains(id))
                {
                    rides.push(ride);
                }
            }
            Remote::Withheld {
                id,
                origin,
                started_on,
            } => {
                sqlx::query(
                    "INSERT INTO integration_withheld
                         (user_id, provider, external_id, origin, started_on)
                     VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
                )
                .bind(user_id)
                .bind(provider.as_str())
                .bind(&id)
                .bind(&origin)
                .bind(started_on)
                .execute(&mut *tx)
                .await?;
                report.withheld += 1;
            }
            Remote::NotRide => report.not_rides += 1,
            Remote::Invalid => report.invalid += 1,
        }
    }
    // Oldest first, as a person would have recorded them.
    rides.sort_by_key(|r| r.started_at);
    let rule = Mapping {
        gear: &mapping,
        without_gear,
    };
    let mut parked = Vec::new();
    for ride in rides {
        if let Some(item) = store(&mut tx, user_id, provider, ride, &rule, &mut report).await? {
            parked.push(item);
        }
    }
    if !parked.is_empty() {
        let notification = Notification::ActivityConflicts(ActivityConflicts {
            source: provider.source(),
            items: parked,
        });
        Notifier::create(&mut tx, jobs, user_id, &notification).await?;
    }
    sqlx::query(
        "UPDATE integration SET synced_at = $3, sync_error = NULL
         WHERE user_id = $1 AND provider = $2",
    )
    .bind(user_id)
    .bind(provider.as_str())
    .bind(started)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(report))
}

/// Keeps the account's bikes for the mapping screen.
pub(super) async fn store_gear(
    db: &PgPool,
    provider: Provider,
    user_id: Uuid,
    gear: &[RemoteBike],
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE integration SET gear = $3 WHERE user_id = $1 AND provider = $2")
        .bind(user_id)
        .bind(provider.as_str())
        .bind(SqlJson(gear))
        .execute(db)
        .await?;
    Ok(())
}

/// The provider's gear id → app bike.
pub(super) async fn gear_mapping(
    db: &mut PgConnection,
    provider: Provider,
    user_id: Uuid,
) -> Result<HashMap<String, Uuid>, sqlx::Error> {
    // A fixed column name per provider, never user input.
    let column = provider.gear_column();
    let rows: Vec<(String, Uuid)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT bp.{column}, c.id
         FROM component c JOIN bike_profile bp ON bp.component_id = c.id
         WHERE c.user_id = $1 AND bp.{column} IS NOT NULL"
    )))
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Where rides go by their gear.
struct Mapping<'a> {
    gear: &'a HashMap<String, Uuid>,
    without_gear: Option<Uuid>,
}

impl Mapping<'_> {
    /// The bike a ride with this gear goes to.
    fn bike_for(&self, gear_id: Option<&str>) -> Option<Uuid> {
        match gear_id {
            Some(g) => self.gear.get(g).copied(),
            None => self.without_gear,
        }
    }
}

/// Stores or updates one ride. Returns the conflict entry if it parked the
/// ride anew.
async fn store(
    db: &mut PgConnection,
    user_id: Uuid,
    provider: Provider,
    mut ride: NewActivity,
    mapping: &Mapping<'_>,
    report: &mut Report,
) -> anyhow::Result<Option<ConflictItem>> {
    ride.bike_id = mapping.bike_for(ride.source_gear_id.as_deref());
    let Ok(ride) = ride.validated() else {
        report.invalid += 1;
        return Ok(None);
    };

    let existing: Option<(Uuid, Option<Uuid>, Option<String>)> = sqlx::query_as(
        "SELECT id, bike_id, source_gear_id FROM activity
         WHERE user_id = $1 AND source = $2 AND external_id = $3",
    )
    .bind(user_id)
    .bind(provider.source().as_str())
    .bind(&ride.external_id)
    .fetch_optional(&mut *db)
    .await?;
    if let Some((id, bike_id, old_gear)) = existing {
        update(db, user_id, id, bike_id, old_gear, &ride, mapping).await?;
        report.updated += 1;
        return Ok(None);
    }

    match activities::find_clash(db, user_id, &ride, None)
        .await
        .map_err(api)?
    {
        Clash::Duplicate(_) => report.duplicates += 1,
        Clash::Overlap(_) => {
            let (conflict_id, new) = conflicts::park(db, user_id, &ride).await.map_err(api)?;
            report.conflicts += 1;
            if new {
                return Ok(Some(ConflictItem {
                    conflict_id,
                    name: ride.name.clone(),
                    started_at: ride.started_at.into(),
                    distance: ride.distance,
                }));
            }
        }
        Clash::None => {
            ride.insert(db, user_id).await.map_err(api)?;
            conflicts::forget(db, user_id, &ride).await.map_err(api)?;
            report.created += 1;
        }
    }
    Ok(None)
}

/// Brings a ride we have up to date with the provider. The bike changes
/// only if the gear did and the ride is still where the old gear put it;
/// times change only if they still fit between the user's other activities.
async fn update(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    bike_id: Option<Uuid>,
    old_gear: Option<String>,
    new: &NewActivity,
    mapping: &Mapping<'_>,
) -> anyhow::Result<()> {
    let bike = if old_gear != new.source_gear_id && bike_id == mapping.bike_for(old_gear.as_deref())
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
             elevation_gain = $7, source_gear_id = $8, origin = $12, device_name = $13,
             elevation_loss = $14,
             started_at = CASE WHEN $9 THEN $10 ELSE started_at END,
             ended_at = CASE WHEN $9 THEN $11 ELSE ended_at END
         WHERE id = $1",
    )
    .bind(id)
    .bind(bike)
    .bind(new.r#type)
    .bind(&new.name)
    .bind(new.distance)
    .bind(new.moving_time)
    .bind(new.elevation_gain)
    .bind(&new.source_gear_id)
    .bind(times_fit)
    .bind(new.started_at)
    .bind(new.ended_at())
    .bind(&new.origin)
    .bind(&new.device_name)
    .bind(new.elevation_loss)
    .execute(db)
    .await?;
    Ok(())
}

/// Remembers the provider rides among `ids` as thrown away, so a sync does
/// not bring them back. Run before deleting them.
pub async fn dismiss(db: &mut PgConnection, user_id: Uuid, ids: &[Uuid]) -> Result<(), ApiError> {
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
