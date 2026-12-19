//! "Remind me later": putting a notification off until a later time.
//!
//! Snoozing changes nothing about what the notification is about (a due
//! rule stays due); it only schedules a [`Resurface`] job for the chosen
//! time. That job asks the notification's kind whether it still applies
//! and in what shape (e.g. which of the rules are still due, with their
//! usage by then), and creates a new notification from that, linked to the
//! snoozed one, which goes out on the user's channels like any other. If
//! nothing applies any more, nothing is sent.
//!
//! Snoozing again before that time moves it; the job for the earlier time
//! finds a different `snoozed_until` and does nothing. A notification comes
//! back once; the new one can be snoozed in turn.

use riverqueue::{InsertOpts, Job, JobArgs, WorkContext, WorkOutcome, Worker, WorkerTimeout};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction, types::Json as SqlJson};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::{Channel, Kind, Notification, Notifier};
use crate::{auth::token_hash, reminders};

/// Earliest time ahead of now a notification can be put off to.
pub const MIN_DELAY: Duration = Duration::minutes(15);
/// Latest time ahead of now a notification can be put off to.
pub const MAX_DELAY: Duration = Duration::days(30);

/// Why a notification cannot be snoozed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnoozeError {
    /// No such notification of this user.
    NotFound,
    /// Its kind cannot be put off (mere news).
    NotSnoozable,
    /// It already came back; snooze the new one instead.
    AlreadyResurfaced,
    /// `until` is less than [`MIN_DELAY`] or more than [`MAX_DELAY`] ahead.
    InvalidUntil,
    /// `items` is empty or names something the notification does not list.
    InvalidItems,
}

/// A notification put off until later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snoozed {
    pub id: Uuid,
    pub kind: Kind,
    pub until: OffsetDateTime,
    /// The items that come again; `None`: all.
    pub items: Option<Vec<Uuid>>,
}

/// Puts `user_id`'s notification `id` off until `until` (whole seconds),
/// inside `tx`: all its items, or only `items` (see
/// [`Notification::item_ids`]). A later call before that time replaces it.
pub async fn snooze(
    tx: &mut Transaction<'_, Postgres>,
    jobs: &riverqueue::Client,
    user_id: Uuid,
    id: Uuid,
    until: OffsetDateTime,
    items: Option<Vec<Uuid>>,
    now: OffsetDateTime,
) -> anyhow::Result<Result<Snoozed, SnoozeError>> {
    let until = until.replace_nanosecond(0)?;
    if until < now + MIN_DELAY || until > now + MAX_DELAY {
        return Ok(Err(SnoozeError::InvalidUntil));
    }
    let row: Option<(String, SqlJson<Notification>, Option<OffsetDateTime>)> = sqlx::query_as(
        "SELECT kind, content, resurfaced_at FROM notification
         WHERE id = $1 AND user_id = $2
         FOR UPDATE",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((kind, SqlJson(content), resurfaced_at)) = row else {
        return Ok(Err(SnoozeError::NotFound));
    };
    let Some(kind) = Kind::ALL.into_iter().find(|k| k.as_str() == kind) else {
        return Ok(Err(SnoozeError::NotSnoozable));
    };
    if !kind.snoozable() {
        return Ok(Err(SnoozeError::NotSnoozable));
    }
    if resurfaced_at.is_some() {
        return Ok(Err(SnoozeError::AlreadyResurfaced));
    }
    let mut items = items;
    if let Some(items) = &mut items {
        let listed = content.item_ids();
        items.sort_unstable();
        items.dedup();
        if items.is_empty() || items.iter().any(|i| !listed.contains(i)) {
            return Ok(Err(SnoozeError::InvalidItems));
        }
    }
    sqlx::query("UPDATE notification SET snoozed_until = $2, snoozed_items = $3 WHERE id = $1")
        .bind(id)
        .bind(until)
        .bind(items.as_deref())
        .execute(&mut **tx)
        .await?;
    let at = riverqueue::jiff::Timestamp::from_second(until.unix_timestamp())?;
    jobs.insert(Resurface {
        notification_id: id,
        until,
    })
    .opts(InsertOpts::default().with_scheduled_at(at))
    .tx(&mut *tx)
    .await?;
    Ok(Ok(Snoozed {
        id,
        kind,
        until,
        items,
    }))
}

/// A notification as the user sees it when deciding about it, e.g. on the
/// page an email's "remind me later" link opens.
#[derive(Debug, Clone)]
pub struct View {
    pub id: Uuid,
    pub content: Notification,
    pub created_at: OffsetDateTime,
    pub snoozed_until: Option<OffsetDateTime>,
    pub snoozed_items: Option<Vec<Uuid>>,
    pub resurfaced_at: Option<OffsetDateTime>,
    /// How many times what it says was snoozed before it (the chain of
    /// `snoozed_from`).
    pub snooze_count: i64,
}

/// `user_id`'s notification `id`.
pub async fn view(db: &PgPool, user_id: Uuid, id: Uuid) -> sqlx::Result<Option<View>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        content: SqlJson<Notification>,
        created_at: OffsetDateTime,
        snoozed_until: Option<OffsetDateTime>,
        snoozed_items: Option<Vec<Uuid>>,
        resurfaced_at: Option<OffsetDateTime>,
        snooze_count: i64,
    }
    let row: Option<Row> = sqlx::query_as(
        "WITH RECURSIVE chain (id, depth) AS (
             SELECT snoozed_from, 1 FROM notification WHERE id = $1 AND user_id = $2
           UNION ALL
             SELECT n.snoozed_from, c.depth + 1
             FROM chain c JOIN notification n ON n.id = c.id
             WHERE c.depth < 100
         )
         SELECT n.content, n.created_at, n.snoozed_until, n.snoozed_items, n.resurfaced_at,
                (SELECT count(*) FROM chain WHERE id IS NOT NULL) AS snooze_count
         FROM notification n
         WHERE n.id = $1 AND n.user_id = $2",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|r| View {
        id,
        content: r.content.0,
        created_at: r.created_at,
        snoozed_until: r.snoozed_until,
        snoozed_items: r.snoozed_items,
        resurfaced_at: r.resurfaced_at,
        snooze_count: r.snooze_count,
    }))
}

/// Undoes a snooze of `user_id`'s notification `id`: it no longer comes
/// again (its pending job finds nothing to do). Fine if it was not snoozed.
pub async fn unsnooze(
    db: &PgPool,
    user_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Result<(), SnoozeError>> {
    let row: Option<Option<OffsetDateTime>> = sqlx::query_scalar(
        "WITH target AS (
             SELECT id, resurfaced_at FROM notification
             WHERE id = $1 AND user_id = $2
             FOR UPDATE
         ), cleared AS (
             UPDATE notification n SET snoozed_until = NULL, snoozed_items = NULL
             FROM target t
             WHERE n.id = t.id AND t.resurfaced_at IS NULL
         )
         SELECT resurfaced_at FROM target",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(match row {
        None => Err(SnoozeError::NotFound),
        Some(Some(_)) => Err(SnoozeError::AlreadyResurfaced),
        Some(None) => Ok(()),
    })
}

/// The user and notification a link token from a delivered message stands
/// for, if it is valid for `notification_id`.
pub async fn link_token_user(
    db: &PgPool,
    notification_id: Uuid,
    token: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT n.user_id FROM notification_delivery d
         JOIN notification n ON n.id = d.notification_id
         WHERE d.notification_id = $1 AND d.link_token_hash = $2",
    )
    .bind(notification_id)
    .bind(token_hash(token))
    .fetch_optional(db)
    .await
}

/// A new random token for the links in the delivery of `notification_id`
/// on `channel`; only its hash is stored. A retried delivery gets a new
/// one, which voids the links of an earlier attempt.
pub(super) async fn new_link_token(
    db: &PgPool,
    notification_id: Uuid,
    channel: Channel,
) -> sqlx::Result<String> {
    let token = hex::encode(rand::random::<[u8; 32]>());
    sqlx::query(
        "UPDATE notification_delivery SET link_token_hash = $3
         WHERE notification_id = $1 AND channel = $2",
    )
    .bind(notification_id)
    .bind(channel.as_str())
    .bind(token_hash(&token))
    .execute(db)
    .await?;
    Ok(token)
}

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
        Notification::PartWorn(worn) => crate::wear::still_worn(tx, user_id, worn, only)
            .await?
            .map(Notification::PartWorn),
        Notification::ActivityConflicts(conflicts) => {
            super::activity_conflicts::still_open(tx, user_id, conflicts, only)
                .await?
                .map(Notification::ActivityConflicts)
        }
        // Not snoozable: news that stays true.
        Notification::ImportFinished(_) => None,
    })
}

/// Job: show a snoozed notification again at the time it was put off to.
#[derive(Debug, Clone, Serialize, Deserialize, JobArgs)]
#[river(
    kind = "notification_resurface",
    queue = "notifications",
    max_attempts = 10
)]
pub struct Resurface {
    pub notification_id: Uuid,
    /// The `snoozed_until` this job is for; a later snooze replaces it.
    #[serde(with = "time::serde::rfc3339")]
    pub until: OffsetDateTime,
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
    #[derive(sqlx::FromRow)]
    struct Row {
        user_id: Uuid,
        content: SqlJson<Notification>,
        snoozed_until: Option<OffsetDateTime>,
        snoozed_items: Option<Vec<Uuid>>,
        resurfaced_at: Option<OffsetDateTime>,
    }
    let row: Option<Row> = sqlx::query_as(
        "SELECT user_id, content, snoozed_until, snoozed_items, resurfaced_at FROM notification
         WHERE id = $1
         FOR UPDATE",
    )
    .bind(args.notification_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(Row {
        user_id,
        content: SqlJson(notification),
        snoozed_until,
        snoozed_items,
        resurfaced_at,
    }) = row
    else {
        return Ok(None);
    };
    if resurfaced_at.is_some() || snoozed_until != Some(args.until) {
        return Ok(None);
    }
    sqlx::query("UPDATE notification SET resurfaced_at = $2 WHERE id = $1")
        .bind(args.notification_id)
        .bind(now)
        .execute(&mut *tx)
        .await?;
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
