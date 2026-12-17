//! Notifications to users, the same way for every kind and channel.
//!
//! - A kind of notification is a type implementing [`Notification`]: it
//!   knows its [`Kind`] and how it reads on each channel. Each kind lives in
//!   a module of its own, e.g. [`service_due`].
//! - A channel is a [`Transport`] that hands a notification over, e.g.
//!   [`email::EmailTransport`]. Push becomes another one.
//! - [`Notifier::create`] stores a notification once, in the transaction of
//!   the change that causes it, together with one [`Deliver`] job per
//!   channel the user wants it on. Each job calls [`Notifier::deliver`],
//!   which hands it to the channel's transport and marks the delivery done.
//!
//! A job that runs again after a crash finds the mark and sends nothing;
//! only a crash between "accepted" and the mark repeats a send, and for
//! email the Message-ID, derived from the notification, lets mail providers
//! drop that copy.

pub mod email;
pub mod service_due;

use std::future::Future;

use anyhow::{Context as _, bail};
use riverqueue::{Job, JobArgs, WorkContext, WorkOutcome, Worker, WorkerTimeout};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sqlx::{PgConnection, PgPool, Postgres, Transaction, types::Json as SqlJson};
use uuid::Uuid;

pub use self::{email::EmailTransport, service_due::ServiceDue};
use crate::mail::Mailer;

pub const QUEUE: &str = "notifications";

/// How a notification reaches the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Service rules that became due.
    ServiceDue,
    /// Imported rides overlap others and wait for the user to resolve them.
    ActivityConflicts,
    /// A long-running import (e.g. a Strava export) finished.
    ImportFinished,
}

impl Kind {
    /// Every kind, in the order settings list them.
    pub const ALL: [Self; 3] = [
        Self::ServiceDue,
        Self::ActivityConflicts,
        Self::ImportFinished,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ServiceDue => "service_due",
            Self::ActivityConflicts => "activity_conflicts",
            Self::ImportFinished => "import_finished",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// Whether the kind is on, on every channel, until the user changes it.
    /// Things the user has to act on are; mere news is not.
    pub fn on_by_default(self) -> bool {
        match self {
            Self::ServiceDue | Self::ActivityConflicts => true,
            Self::ImportFinished => false,
        }
    }
}

/// One kind of notification: what it says, and how it reads on each
/// channel. Stored as JSON, so it must survive a round trip through serde.
pub trait Notification: Send + Sync {
    fn kind(&self) -> Kind;

    /// The email for it.
    fn email(&self) -> EmailContent;
}

/// Subject and plain-text body of a notification email.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailContent {
    pub subject: String,
    pub body: String,
}

/// Reads a stored notification back as its type. Each kind with a type
/// needs a line here.
fn decode(kind: &str, content: serde_json::Value) -> anyhow::Result<Box<dyn Notification>> {
    fn of<N: Notification + DeserializeOwned + 'static>(
        content: serde_json::Value,
    ) -> anyhow::Result<Box<dyn Notification>> {
        Ok(Box::new(serde_json::from_value::<N>(content)?))
    }
    match Kind::parse(kind) {
        Some(Kind::ServiceDue) => of::<ServiceDue>(content),
        Some(k @ (Kind::ActivityConflicts | Kind::ImportFinished)) => {
            bail!("no notification type for kind {}", k.as_str())
        }
        None => bail!("unknown notification kind {kind}"),
    }
    .with_context(|| format!("decoding a {kind} notification"))
}

/// The user a notification goes to.
#[derive(Debug, Clone)]
pub struct Recipient {
    pub user_id: Uuid,
    pub email: String,
}

/// A channel that hands notifications over, e.g. to a mail server.
pub trait Transport: Send + Sync {
    const CHANNEL: Channel;

    /// Sends `notification` (stored as `id`) to `to`. Called once per
    /// notification, apart from retries after a crash or failure.
    fn send(
        &self,
        id: Uuid,
        to: &Recipient,
        notification: &dyn Notification,
    ) -> impl Future<Output = anyhow::Result<()>> + Send;
}

/// Creates notifications and delivers them on every channel.
#[derive(Clone)]
pub struct Notifier {
    db: PgPool,
    email: EmailTransport,
}

impl Notifier {
    pub fn new(db: PgPool, mailer: Mailer) -> Self {
        Self {
            db,
            email: EmailTransport::new(mailer),
        }
    }

    /// Stores `notification` for `user_id` and queues its delivery on every
    /// channel the user wants it on, inside `tx`: it goes out only if `tx`
    /// commits. With no such channel it is stored but not sent.
    ///
    /// Needs only the transaction and the job client, not the transports,
    /// so whoever causes a notification can create it without a `Notifier`.
    pub async fn create<N: Notification + Serialize>(
        tx: &mut Transaction<'_, Postgres>,
        jobs: &riverqueue::Client,
        user_id: Uuid,
        notification: &N,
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
            kind: String,
            content: SqlJson<serde_json::Value>,
            delivered_at: Option<time::OffsetDateTime>,
        }
        let row: Option<Row> = sqlx::query_as(
            "SELECT u.id AS user_id, u.email, n.kind, n.content, d.delivered_at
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
            kind,
            content: SqlJson(content),
            delivered_at,
        }) = row
        else {
            // The user was deleted meanwhile.
            return Ok(false);
        };
        if delivered_at.is_some() {
            return Ok(false);
        }
        let notification = decode(&kind, content)?;
        let mut conn = self.db.acquire().await?;
        if !wanted(&mut conn, user_id, notification.kind(), channel).await? {
            sqlx::query(
                "DELETE FROM notification_delivery WHERE notification_id = $1 AND channel = $2",
            )
            .bind(notification_id)
            .bind(channel.as_str())
            .execute(&mut *conn)
            .await?;
            return Ok(false);
        }
        drop(conn);

        let to = Recipient { user_id, email };
        match channel {
            Channel::Email => {
                self.email
                    .send(notification_id, &to, &*notification)
                    .await?
            }
        }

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

/// Text for a header or one line: no line breaks or other control
/// characters.
pub(crate) fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}
