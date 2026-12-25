//! Stored notifications and their deliveries.

use sqlx::{PgConnection, PgPool, types::Json as SqlJson};
use time::OffsetDateTime;
use uuid::Uuid;

use super::content::{Channel, Kind, Notification};
use super::snooze::LINK_TTL_DAYS;
use crate::auth::{UnitSystem, token_hash};

/// Stores `notification` for the user; `snoozed_from` is the snoozed one it
/// repeats.
pub(super) async fn insert(
    db: &mut PgConnection,
    user_id: Uuid,
    notification: &Notification,
    snoozed_from: Option<Uuid>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO notification (user_id, kind, content, snoozed_from)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(user_id)
    .bind(notification.kind())
    .bind(SqlJson(notification))
    .bind(snoozed_from)
    .fetch_one(db)
    .await
}

/// Notes that notification `id` is to go out on `channel`.
pub(super) async fn add_delivery(
    db: &mut PgConnection,
    id: Uuid,
    channel: Channel,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO notification_delivery (notification_id, channel) VALUES ($1, $2)")
        .bind(id)
        .bind(channel)
        .execute(db)
        .await?;
    Ok(())
}

/// What is needed to deliver a notification on a channel.
#[derive(sqlx::FromRow)]
pub(super) struct Delivery {
    pub(super) user_id: Uuid,
    pub(super) email: String,
    pub(super) unit_system: UnitSystem,
    pub(super) content: SqlJson<Notification>,
    pub(super) delivered_at: Option<OffsetDateTime>,
    /// The user's settings right now, `None` where at the default.
    pub(super) channel_enabled: Option<bool>,
    pub(super) kind_enabled: Option<bool>,
}

/// The delivery of notification `id` on `channel`; `None` if it is gone,
/// e.g. with the user.
pub(super) async fn delivery(
    db: &PgPool,
    id: Uuid,
    channel: Channel,
) -> sqlx::Result<Option<Delivery>> {
    sqlx::query_as(
        "SELECT u.id AS user_id, u.email, u.unit_system, n.content, d.delivered_at,
                cs.enabled AS channel_enabled, ks.enabled AS kind_enabled
         FROM notification_delivery d
         JOIN notification n ON n.id = d.notification_id
         JOIN app_user u ON u.id = n.user_id
         LEFT JOIN notification_channel_setting cs
                ON cs.user_id = u.id AND cs.channel = d.channel
         LEFT JOIN notification_kind_setting ks
                ON ks.user_id = u.id AND ks.kind = n.kind AND ks.channel = d.channel
         WHERE d.notification_id = $1 AND d.channel = $2",
    )
    .bind(id)
    .bind(channel)
    .fetch_optional(db)
    .await
}

/// Drops a delivery the user no longer wants.
pub(super) async fn drop_delivery(db: &PgPool, id: Uuid, channel: Channel) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM notification_delivery WHERE notification_id = $1 AND channel = $2")
        .bind(id)
        .bind(channel)
        .execute(db)
        .await?;
    Ok(())
}

/// The channel accepted the notification.
pub(super) async fn set_delivered(db: &PgPool, id: Uuid, channel: Channel) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE notification_delivery SET delivered_at = now(), error = NULL
         WHERE notification_id = $1 AND channel = $2",
    )
    .bind(id)
    .bind(channel)
    .execute(db)
    .await?;
    Ok(())
}

/// Notes why the last attempt to deliver failed.
pub(super) async fn set_error(
    db: &PgPool,
    id: Uuid,
    channel: Channel,
    error: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE notification_delivery SET error = $3
         WHERE notification_id = $1 AND channel = $2",
    )
    .bind(id)
    .bind(channel)
    .bind(error)
    .execute(db)
    .await?;
    Ok(())
}

/// Keeps the hash of the token in the delivered message's links.
pub(super) async fn set_link_token(
    db: &PgPool,
    id: Uuid,
    channel: Channel,
    hash: &[u8],
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE notification_delivery SET link_token_hash = $3
         WHERE notification_id = $1 AND channel = $2",
    )
    .bind(id)
    .bind(channel)
    .bind(hash)
    .execute(db)
    .await?;
    Ok(())
}

/// The user and notification a link token from a delivered message stands
/// for, if it is valid for `notification_id` and not too old.
pub(super) async fn link_token_user(
    db: &PgPool,
    notification_id: Uuid,
    token: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT n.user_id FROM notification_delivery d
         JOIN notification n ON n.id = d.notification_id
         WHERE d.notification_id = $1 AND d.link_token_hash = $2
           AND n.created_at > now() - make_interval(days => $3)",
    )
    .bind(notification_id)
    .bind(token_hash(token))
    .bind(LINK_TTL_DAYS)
    .fetch_optional(db)
    .await
}

/// What a link token from the delivered message `notification_id` can turn
/// off: the user, the kind and the channel it came on. Like
/// [`link_token_user`].
pub(super) async fn link_token_subscription(
    db: &mut PgConnection,
    notification_id: Uuid,
    token: &str,
) -> sqlx::Result<Option<(Uuid, Kind, Channel)>> {
    sqlx::query_as(
        "SELECT n.user_id, n.kind, d.channel FROM notification_delivery d
         JOIN notification n ON n.id = d.notification_id
         WHERE d.notification_id = $1 AND d.link_token_hash = $2
           AND n.created_at > now() - make_interval(days => $3)",
    )
    .bind(notification_id)
    .bind(token_hash(token))
    .bind(LINK_TTL_DAYS)
    .fetch_optional(db)
    .await
}

/// A notification as the user sees it when deciding about it, e.g. on the
/// page an email's "remind me later" link opens.
#[derive(Debug, Clone)]
pub(super) struct View {
    pub(super) id: Uuid,
    pub(super) content: Notification,
    pub(super) created_at: OffsetDateTime,
    pub(super) snoozed_until: Option<OffsetDateTime>,
    pub(super) snoozed_items: Option<Vec<Uuid>>,
    pub(super) resurfaced_at: Option<OffsetDateTime>,
    /// How many times what it says was snoozed before it (the chain of
    /// `snoozed_from`).
    pub(super) snooze_count: i64,
}

/// `user_id`'s notification `id`.
pub(super) async fn view(db: &PgPool, user_id: Uuid, id: Uuid) -> sqlx::Result<Option<View>> {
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

/// The kind and content of the user's notification `id` and when it came
/// again, locked until the transaction ends.
pub(super) async fn lock(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<(Kind, Notification, Option<OffsetDateTime>)>> {
    let row: Option<(Kind, SqlJson<Notification>, Option<OffsetDateTime>)> = sqlx::query_as(
        "SELECT kind, content, resurfaced_at FROM notification
         WHERE id = $1 AND user_id = $2
         FOR UPDATE",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|(kind, SqlJson(content), resurfaced_at)| (kind, content, resurfaced_at)))
}

/// Puts notification `id` off until `until`, all of it or some `items`.
pub(super) async fn set_snoozed(
    db: &mut PgConnection,
    id: Uuid,
    until: OffsetDateTime,
    items: Option<&[Uuid]>,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE notification SET snoozed_until = $2, snoozed_items = $3 WHERE id = $1")
        .bind(id)
        .bind(until)
        .bind(items)
        .execute(db)
        .await?;
    Ok(())
}

/// Undoes [`set_snoozed`] unless the notification came again already.
/// Returns when it did (`Some(None)`: not yet), `None` if there is no such
/// notification of the user.
pub(super) async fn clear_snoozed(
    db: &PgPool,
    user_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<Option<OffsetDateTime>>> {
    sqlx::query_scalar(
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
    .await
}

/// A notification that is due to come again.
#[derive(sqlx::FromRow)]
pub struct Snoozed {
    pub user_id: Uuid,
    pub content: SqlJson<Notification>,
    pub snoozed_until: Option<OffsetDateTime>,
    pub snoozed_items: Option<Vec<Uuid>>,
    pub resurfaced_at: Option<OffsetDateTime>,
}

/// Notification `id` with its snooze, locked until the transaction ends.
pub async fn lock_snoozed(db: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<Snoozed>> {
    sqlx::query_as(
        "SELECT user_id, content, snoozed_until, snoozed_items, resurfaced_at FROM notification
         WHERE id = $1
         FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

/// Notes that a snoozed notification came again, or no longer applied.
pub async fn set_resurfaced(
    db: &mut PgConnection,
    id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE notification SET resurfaced_at = $2 WHERE id = $1")
        .bind(id)
        .bind(now)
        .execute(db)
        .await?;
    Ok(())
}
