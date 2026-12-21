//! Notifications to users, the same way for every kind and channel.
//!
//! - [`Notification`] says what happened, without any channel in mind: one
//!   variant per kind, with its data in a module of its own (e.g.
//!   [`service_due`]).
//! - A channel implements [`Transport`]: it shapes each kind its own way
//!   and hands it over, e.g. [`EmailTransport`] with one email module per
//!   kind. Push becomes another transport and a variant of
//!   [`AnyTransport`]; nothing in this module names a channel.
//! - [`Notifier::create`] stores a notification once, in the transaction of
//!   the change that causes it, together with one [`Deliver`] job per
//!   channel the user wants it on. Each job calls [`Notifier::deliver`],
//!   which hands it to that channel's transport and marks the delivery done.
//!
//! "Remind me later" ([`snooze`]) puts a notification off until a later
//! time; then it comes again as a new notification made from the current
//! state, if it still applies. Channels only offer the action (a link in an
//! email, later a push action) through [`Actions`].
//!
//! A job that runs again after a crash finds the mark and sends nothing;
//! only a crash between "accepted" and the mark repeats a send, which the
//! transport can let its receiver drop by the notification's id (for email,
//! the Message-ID).

pub mod activity_conflicts;
pub mod email;
pub mod import_finished;
pub mod part_worn;
pub mod service_due;
pub mod snooze;
mod transport;

use anyhow::Context as _;
use riverqueue::{Job, JobArgs, WorkContext, WorkOutcome, Worker, WorkerTimeout};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool, Postgres, Transaction, types::Json as SqlJson};
use uuid::Uuid;

pub use self::{
    activity_conflicts::ActivityConflicts,
    email::EmailTransport,
    import_finished::ImportFinished,
    part_worn::PartWorn,
    service_due::ServiceDue,
    snooze::{Resurface, ResurfaceWorker},
    transport::{Actions, AnyTransport, Recipient, Transport},
};

pub const QUEUE: &str = "notifications";

/// How a notification reaches the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Channel {
    Email,
}

impl Channel {
    /// Every channel, in the order settings list them.
    pub const ALL: [Self; 1] = [Self::Email];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Email => "email",
        }
    }
}

/// What a notification is about; users turn kinds on and off per channel.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[schema(as = NotificationKind)]
pub enum Kind {
    /// Service rules that became due.
    ServiceDue,
    /// A measurement shows a part is worn out.
    PartWorn,
    /// Imported rides overlap others and wait for the user to resolve them.
    ActivityConflicts,
    /// A long-running import (e.g. a Strava export) finished.
    ImportFinished,
}

impl Kind {
    /// Every kind, in the order settings list them.
    pub const ALL: [Self; 4] = [
        Self::ServiceDue,
        Self::PartWorn,
        Self::ActivityConflicts,
        Self::ImportFinished,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ServiceDue => "service_due",
            Self::PartWorn => "part_worn",
            Self::ActivityConflicts => "activity_conflicts",
            Self::ImportFinished => "import_finished",
        }
    }

    /// Whether the user can put it off until later ("remind me later"):
    /// things to act on can, mere news cannot.
    pub fn snoozable(self) -> bool {
        match self {
            Self::ServiceDue | Self::PartWorn | Self::ActivityConflicts => true,
            Self::ImportFinished => false,
        }
    }

    /// Whether the kind is on, on every channel, until the user changes it.
    /// Things the user has to act on are; mere news is not.
    pub fn on_by_default(self) -> bool {
        match self {
            Self::ServiceDue | Self::PartWorn | Self::ActivityConflicts => true,
            Self::ImportFinished => false,
        }
    }
}

/// What happened, without any channel in mind. Stored as JSON, tagged
/// by kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Notification {
    /// Service rules that became due.
    ServiceDue(ServiceDue),
    /// Parts a measurement shows worn out.
    PartWorn(PartWorn),
    /// Rides a background import parked because they overlap others.
    ActivityConflicts(ActivityConflicts),
    /// An import finished reading.
    ImportFinished(ImportFinished),
}

impl Notification {
    pub fn kind(&self) -> Kind {
        match self {
            Self::ServiceDue(_) => Kind::ServiceDue,
            Self::PartWorn(_) => Kind::PartWorn,
            Self::ActivityConflicts(_) => Kind::ActivityConflicts,
            Self::ImportFinished(_) => Kind::ImportFinished,
        }
    }

    /// The ids of the things it lists, which the user can snooze one by
    /// one (for `service_due`: the rules).
    pub fn item_ids(&self) -> Vec<Uuid> {
        match self {
            Self::ServiceDue(due) => due.items.iter().map(|i| i.rule_id).collect(),
            Self::PartWorn(worn) => worn.items.iter().map(|i| i.component_id).collect(),
            Self::ActivityConflicts(c) => c.items.iter().map(|i| i.conflict_id).collect(),
            Self::ImportFinished(_) => Vec::new(),
        }
    }
}

/// Creates notifications and delivers them through the transports it was
/// given, one per channel.
#[derive(Clone)]
pub struct Notifier {
    db: PgPool,
    transports: Vec<AnyTransport>,
}

impl Notifier {
    pub fn new(db: PgPool, transports: Vec<AnyTransport>) -> Self {
        Self { db, transports }
    }

    /// Stores `notification` for `user_id` and queues its delivery on every
    /// channel the user wants it on, inside `tx`: it goes out only if `tx`
    /// commits. With no such channel it is stored but not sent.
    ///
    /// Needs only the transaction and the job client, not the transports,
    /// so whoever causes a notification can create it without a `Notifier`.
    pub async fn create(
        tx: &mut Transaction<'_, Postgres>,
        jobs: &riverqueue::Client,
        user_id: Uuid,
        notification: &Notification,
    ) -> anyhow::Result<Uuid> {
        Self::create_from(tx, jobs, user_id, notification, None).await
    }

    /// [`create`](Self::create), showing the snoozed notification
    /// `snoozed_from` again if given.
    pub(crate) async fn create_from(
        tx: &mut Transaction<'_, Postgres>,
        jobs: &riverqueue::Client,
        user_id: Uuid,
        notification: &Notification,
        snoozed_from: Option<Uuid>,
    ) -> anyhow::Result<Uuid> {
        let kind = notification.kind();
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO notification (user_id, kind, content, snoozed_from)
             VALUES ($1, $2, $3, $4) RETURNING id",
        )
        .bind(user_id)
        .bind(kind.as_str())
        .bind(SqlJson(notification))
        .bind(snoozed_from)
        .fetch_one(&mut **tx)
        .await?;
        for channel in Channel::ALL {
            if !wanted(tx, user_id, kind, channel).await? {
                continue;
            }
            sqlx::query(
                "INSERT INTO notification_delivery (notification_id, channel) VALUES ($1, $2)",
            )
            .bind(id)
            .bind(channel.as_str())
            .execute(&mut **tx)
            .await?;
            jobs.insert(Deliver {
                notification_id: id,
                channel,
            })
            .tx(&mut *tx)
            .await?;
        }
        Ok(id)
    }

    /// Sends a notification on `channel` unless that happened already, or
    /// the user has turned the channel or kind off since it was created
    /// (then the delivery is dropped). Returns whether it sent it now.
    pub async fn deliver(&self, notification_id: Uuid, channel: Channel) -> anyhow::Result<bool> {
        #[derive(sqlx::FromRow)]
        struct Row {
            user_id: Uuid,
            email: String,
            unit_system: crate::auth::UnitSystem,
            content: SqlJson<Notification>,
            delivered_at: Option<time::OffsetDateTime>,
            // The user's settings right now, `None` where at the default.
            channel_enabled: Option<bool>,
            kind_enabled: Option<bool>,
        }
        let row: Option<Row> = sqlx::query_as(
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
        .bind(notification_id)
        .bind(channel.as_str())
        .fetch_optional(&self.db)
        .await?;
        let Some(Row {
            user_id,
            email,
            unit_system,
            content: SqlJson(notification),
            delivered_at,
            channel_enabled,
            kind_enabled,
        }) = row
        else {
            // The user was deleted meanwhile.
            return Ok(false);
        };
        if delivered_at.is_some() {
            return Ok(false);
        }
        // Turned off since it was created: drop the delivery.
        let wanted = channel_enabled.unwrap_or(true)
            && kind_enabled.unwrap_or(notification.kind().on_by_default());
        if !wanted {
            sqlx::query(
                "DELETE FROM notification_delivery WHERE notification_id = $1 AND channel = $2",
            )
            .bind(notification_id)
            .bind(channel.as_str())
            .execute(&self.db)
            .await?;
            return Ok(false);
        }

        let transport = self
            .transports
            .iter()
            .find(|t| t.channel() == channel)
            .with_context(|| format!("no transport for channel {}", channel.as_str()))?;
        let to = Recipient {
            user_id,
            email,
            unit_system,
        };
        let actions = Actions {
            snooze_token: if notification.kind().snoozable() {
                Some(snooze::new_link_token(&self.db, notification_id, channel).await?)
            } else {
                None
            },
        };
        transport
            .send(notification_id, &to, &notification, &actions)
            .await?;

        sqlx::query(
            "UPDATE notification_delivery SET delivered_at = now(), error = NULL
             WHERE notification_id = $1 AND channel = $2",
        )
        .bind(notification_id)
        .bind(channel.as_str())
        .execute(&self.db)
        .await?;
        Ok(true)
    }
}

/// Whether `user_id` wants notifications of `kind` on `channel`: the channel
/// and the kind on it must both be on. Channels are on unless the user
/// turned them off; kinds start at [`Kind::on_by_default`].
/// [`Notifier::deliver`] checks the same in its own query.
pub async fn wanted(
    db: &mut PgConnection,
    user_id: Uuid,
    kind: Kind,
    channel: Channel,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT coalesce((SELECT enabled FROM notification_channel_setting
                          WHERE user_id = $1 AND channel = $3), true)
            AND coalesce((SELECT enabled FROM notification_kind_setting
                          WHERE user_id = $1 AND kind = $2 AND channel = $3), $4)",
    )
    .bind(user_id)
    .bind(kind.as_str())
    .bind(channel.as_str())
    .bind(kind.on_by_default())
    .fetch_one(db)
    .await
}

/// Job: deliver one notification on one channel.
#[derive(Debug, Clone, Serialize, Deserialize, JobArgs)]
#[river(
    kind = "notification_deliver",
    queue = "notifications",
    max_attempts = 10
)]
pub struct Deliver {
    pub notification_id: Uuid,
    pub channel: Channel,
}

pub struct DeliverWorker {
    pub notifier: Notifier,
}

impl Worker<Deliver> for DeliverWorker {
    type Error = anyhow::Error;

    fn timeout(&self, _job: &Job<Deliver>) -> WorkerTimeout {
        // Above lettre's own SMTP timeout of a minute.
        WorkerTimeout::After(std::time::Duration::from_mins(2))
    }

    async fn work(&self, _context: WorkContext, job: Job<Deliver>) -> anyhow::Result<WorkOutcome> {
        let Deliver {
            notification_id,
            channel,
        } = job.args;
        if let Err(err) = self.notifier.deliver(notification_id, channel).await {
            sqlx::query(
                "UPDATE notification_delivery SET error = $3
                 WHERE notification_id = $1 AND channel = $2",
            )
            .bind(notification_id)
            .bind(channel.as_str())
            .bind(format!("{err:#}"))
            .execute(&self.notifier.db)
            .await?;
            return Err(err);
        }
        Ok(WorkOutcome::Complete)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_tagged_by_kind() {
        let n = Notification::ServiceDue(ServiceDue { items: vec![] });
        let json = serde_json::to_value(&n).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind": "service_due", "items": []})
        );
        assert_eq!(serde_json::from_value::<Notification>(json).unwrap(), n);
        assert_eq!(n.kind().as_str(), "service_due");
    }
}
