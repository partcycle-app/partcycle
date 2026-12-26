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
//! The bike follows the gear mapping (table `gear_mapping`):
//! mapped gear → that bike, no gear → the link's `without_gear` bike,
//! unmapped gear → no bike until the user maps it. A ride the user moved to
//! another bike by hand keeps it.

use std::{collections::HashMap, slice, sync::Arc};

use domain::activity::Provider;
use riverqueue::{
    BoxError, Job, JobArgs, WorkCancelled, WorkContext, WorkOutcome, Worker, WorkerTimeout,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::{
    provider::{Remote, Service, UpstreamError},
    registry::Integrations,
    store::{self, ConnectionStatus},
};
use crate::{
    activities::{
        conflicts::store as conflicts,
        store::{self as activities, Clash, NewActivity},
    },
    bikes::mapping,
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
                store::set_unauthorized(&self.db, provider, user_id).await?;
                Ok(WorkOutcome::Complete)
            }
            _ => Err(err.into()),
        }
    }
}

impl Worker<SyncDue> for SyncDueWorker {
    type Error = anyhow::Error;

    async fn work(&self, context: WorkContext, _job: Job<SyncDue>) -> anyhow::Result<WorkOutcome> {
        let due = store::due(&self.db, SYNC_EVERY).await?;
        let client = context
            .client()
            .ok_or_else(|| anyhow::anyhow!("job context without client"))?;
        for (provider, user_id) in due {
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
    let Some(linked) = store::credentials(&mut conn, cipher, provider, user_id).await? else {
        return Ok(None);
    };
    let link = store::sync_state(&mut conn, provider, user_id).await?;
    drop(conn);

    let gear = service.gear(&linked).await?;
    store::set_gear(db, provider, user_id, &gear).await?;
    if link.status != ConnectionStatus::Active {
        // Waiting for the mapping: only the gear is needed.
        return Ok(Some(Report::default()));
    }

    let from = match (full, link.synced_at) {
        (false, Some(last)) => Some((last - OVERLAP).date()),
        _ => link.history_from,
    };
    let list = service.activities(&linked, from).await?;

    let mut tx = db.begin().await?;
    activities::lock_user(&mut tx, user_id).await.map_err(api)?;
    let mapping = mapping::by_gear(&mut tx, user_id, provider.source()).await?;
    let dismissed = store::dismissed(&mut tx, provider, user_id).await?;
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
                store::withhold(
                    &mut tx,
                    provider,
                    user_id,
                    &id,
                    origin.as_deref(),
                    started_on,
                )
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
        without_gear: link.without_gear,
    };
    let mut parked = Vec::new();
    for ride in rides {
        if let Some(item) = take_in(&mut tx, user_id, ride, &rule, &mut report).await? {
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
    store::synced(&mut tx, provider, user_id, started).await?;
    tx.commit().await?;
    Ok(Some(report))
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
async fn take_in(
    db: &mut PgConnection,
    user_id: Uuid,
    mut ride: NewActivity,
    mapping: &Mapping<'_>,
    report: &mut Report,
) -> anyhow::Result<Option<ConflictItem>> {
    ride.bike_id = mapping.bike_for(ride.source_gear_id.as_deref());
    let Ok(ride) = ride.validated() else {
        report.invalid += 1;
        return Ok(None);
    };

    let existing =
        activities::find_external(db, user_id, ride.source, ride.external_id.as_deref()).await?;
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
            conflicts::forget(db, user_id, slice::from_ref(&ride))
                .await
                .map_err(api)?;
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
    activities::refresh(db, id, bike, new, times_fit).await?;
    Ok(())
}
