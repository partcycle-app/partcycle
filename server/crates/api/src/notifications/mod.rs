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
//! A job that runs again after a crash finds the mark and sends nothing;
//! only a crash between "accepted" and the mark repeats a send, which the
//! transport can let its receiver drop by the notification's id (for email,
//! the Message-ID).

pub mod email;
pub mod service_due;
mod transport;

use anyhow::Context as _;
use riverqueue::{Job, JobArgs, WorkContext, WorkOutcome, Worker, WorkerTimeout};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction, types::Json as SqlJson};
use uuid::Uuid;

pub use self::{
    email::EmailTransport,
    service_due::ServiceDue,
    transport::{AnyTransport, Recipient, Transport},
};

pub const QUEUE: &str = "notifications";

/// How a notification reaches the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Email,
}

impl Channel {
    /// Every channel.
    pub const ALL: [Self; 1] = [Self::Email];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Email => "email",
        }
    }
}

/// What a notification is about. Stored next to it, so it can be queried
/// without reading the content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Service rules that became due.
    ServiceDue,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ServiceDue => "service_due",
        }
    }
}

/// What happened, without any channel in mind. Stored as JSON, tagged
/// by kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Notification {
    /// Service rules that became due.
    ServiceDue(ServiceDue),
}

impl Notification {
    pub fn kind(&self) -> Kind {
        match self {
            Self::ServiceDue(_) => Kind::ServiceDue,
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
    /// channel, inside `tx`: it goes out only if `tx` commits.
    ///
    /// Needs only the transaction and the job client, not the transports,
    /// so whoever causes a notification can create it without a `Notifier`.
    pub async fn create(
        tx: &mut Transaction<'_, Postgres>,
        jobs: &riverqueue::Client,
        user_id: Uuid,
        notification: &Notification,
    ) -> anyhow::Result<Uuid> {
        let kind = notification.kind();
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO notification (user_id, kind, content) VALUES ($1, $2, $3) RETURNING id",
        )
        .bind(user_id)
        .bind(kind.as_str())
        .bind(SqlJson(notification))
        .fetch_one(&mut **tx)
        .await?;
        // Per-user channel settings decide this later.
        for channel in Channel::ALL {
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

    /// Sends a notification on `channel` unless that happened already.
    /// Returns whether it sent it now.
    pub async fn deliver(&self, notification_id: Uuid, channel: Channel) -> anyhow::Result<bool> {
        #[derive(sqlx::FromRow)]
        struct Row {
            user_id: Uuid,
            email: String,
            content: SqlJson<Notification>,
            delivered_at: Option<time::OffsetDateTime>,
        }
        let row: Option<Row> = sqlx::query_as(
            "SELECT u.id AS user_id, u.email, n.content, d.delivered_at
             FROM notification_delivery d
             JOIN notification n ON n.id = d.notification_id
             JOIN app_user u ON u.id = n.user_id
             WHERE d.notification_id = $1 AND d.channel = $2",
        )
        .bind(notification_id)
        .bind(channel.as_str())
        .fetch_optional(&self.db)
        .await?;
        let Some(Row {
            user_id,
            email,
            content: SqlJson(notification),
            delivered_at,
        }) = row
        else {
            // The user was deleted meanwhile.
            return Ok(false);
        };
        if delivered_at.is_some() {
            return Ok(false);
        }

        let transport = self
            .transports
            .iter()
            .find(|t| t.channel() == channel)
            .with_context(|| format!("no transport for channel {}", channel.as_str()))?;
        let to = Recipient { user_id, email };
        transport.send(notification_id, &to, &notification).await?;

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
        WorkerTimeout::After(std::time::Duration::from_secs(2 * 60))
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
