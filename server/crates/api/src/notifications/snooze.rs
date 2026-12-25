//! "Remind me later": putting a notification off until a later time.
//!
//! Snoozing changes nothing about what the notification is about (a due
//! rule stays due); it only schedules a [`Resurface`] job for the chosen
//! time. That job ([`crate::resurface`]) asks whether it still applies and
//! in what shape (e.g. which of the rules are still due, with their
//! usage by then), and creates a new notification from that, linked to the
//! snoozed one, which goes out on the user's channels like any other. If
//! nothing applies any more, nothing is sent.
//!
//! Snoozing again before that time moves it; the job for the earlier time
//! finds a different `snoozed_until` and does nothing. A notification comes
//! back once; the new one can be snoozed in turn.

use riverqueue::{InsertOpts, JobArgs};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::{
    content::{Channel, Kind},
    store,
};
use crate::auth::token_hash;

/// Earliest time ahead of now a notification can be put off to.
pub const MIN_DELAY: Duration = Duration::minutes(15);
/// Latest time ahead of now a notification can be put off to.
pub const MAX_DELAY: Duration = Duration::days(30);

/// How long the links in a delivered message work.
pub const LINK_TTL_DAYS: i32 = 60;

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
/// [`Notification::item_ids`](super::Notification::item_ids)). A later call before that time replaces it.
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
    let Some((kind, content, resurfaced_at)) = store::lock(tx, user_id, id).await? else {
        return Ok(Err(SnoozeError::NotFound));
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
    store::set_snoozed(tx, id, until, items.as_deref()).await?;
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

/// Undoes a snooze of `user_id`'s notification `id`: it no longer comes
/// again (its pending job finds nothing to do). Fine if it was not snoozed.
pub async fn unsnooze(
    db: &PgPool,
    user_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Result<(), SnoozeError>> {
    Ok(match store::clear_snoozed(db, user_id, id).await? {
        None => Err(SnoozeError::NotFound),
        Some(Some(_)) => Err(SnoozeError::AlreadyResurfaced),
        Some(None) => Ok(()),
    })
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
    store::set_link_token(db, notification_id, channel, &token_hash(&token)).await?;
    Ok(token)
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
