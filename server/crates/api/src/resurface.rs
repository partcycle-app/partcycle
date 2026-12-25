//! Bringing snoozed notifications back (see [`crate::notifications::snooze`]).
//!
//! What a notification is about may have changed since it was put off, so
//! this asks the area it comes from (service rules, wear, ride conflicts)
//! for its current state. It lives outside `notifications`, which knows
//! nothing about those areas.

use riverqueue::{Job, WorkContext, WorkOutcome, Worker, WorkerTimeout};
use sqlx::{PgPool, Postgres, Transaction, types::Json as SqlJson};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    activities::conflicts::store as conflicts,
    maintenance::{reminders, wear_alerts},
    notifications::{
        Notification, Notifier,
        snooze::Resurface,
        store::{self, Snoozed},
    },
};

/// The notification as it would be now: `None` if it no longer applies.
async fn refresh(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    notification: &Notification,
    only: Option<&[Uuid]>,
    now: OffsetDateTime,
) -> anyhow::Result<Option<Notification>> {
    Ok(match notification {
        Notification::ServiceDue(due) => reminders::still_due(tx, user_id, due, only, now)
            .await?
            .map(Notification::ServiceDue),
        Notification::PartWorn(worn) => wear_alerts::still_worn(tx, user_id, worn, only)
            .await?
            .map(Notification::PartWorn),
        Notification::ActivityConflicts(parked) => conflicts::still_open(tx, user_id, parked, only)
            .await?
            .map(Notification::ActivityConflicts),
        // Not snoozable: news that stays true.
        Notification::ImportFinished(_) => None,
    })
}

pub struct ResurfaceWorker {
    pub db: PgPool,
}

impl Worker<Resurface> for ResurfaceWorker {
    type Error = anyhow::Error;

    fn timeout(&self, _job: &Job<Resurface>) -> WorkerTimeout {
        WorkerTimeout::After(std::time::Duration::from_mins(1))
    }

    async fn work(&self, context: WorkContext, job: Job<Resurface>) -> anyhow::Result<WorkOutcome> {
        let jobs = context
            .client()
            .ok_or_else(|| anyhow::anyhow!("job context without client"))?;
        resurface(&self.db, jobs, &job.args, OffsetDateTime::now_utc()).await?;
        Ok(WorkOutcome::Complete)
    }
}

/// Shows the snoozed notification again if it still applies. Returns the
/// new notification's id. Does nothing if it was snoozed to another time
/// since, or came back already (a retried job).
pub async fn resurface(
    db: &PgPool,
    jobs: &riverqueue::Client,
    args: &Resurface,
    now: OffsetDateTime,
) -> anyhow::Result<Option<Uuid>> {
    let mut tx = db.begin().await?;
    let Some(Snoozed {
        user_id,
        content: SqlJson(notification),
        snoozed_until,
        snoozed_items,
        resurfaced_at,
    }) = store::lock_snoozed(&mut tx, args.notification_id).await?
    else {
        return Ok(None);
    };
    if resurfaced_at.is_some() || snoozed_until != Some(args.until) {
        return Ok(None);
    }
    store::set_resurfaced(&mut tx, args.notification_id, now).await?;
    let created = match refresh(
        &mut tx,
        user_id,
        &notification,
        snoozed_items.as_deref(),
        now,
    )
    .await?
    {
        Some(fresh) => Some(
            Notifier::create_from(&mut tx, jobs, user_id, &fresh, Some(args.notification_id))
                .await?,
        ),
        None => None,
    };
    tx.commit().await?;
    Ok(created)
}
