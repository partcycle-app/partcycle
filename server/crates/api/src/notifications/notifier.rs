//! Creating notifications and delivering them in the background.

use anyhow::Context as _;
use riverqueue::{Job, JobArgs, WorkContext, WorkOutcome, Worker, WorkerTimeout};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::{
    channels::AnyTransport,
    content::{Channel, Notification},
    settings, snooze, store,
    transport::{Actions, Recipient, Transport},
};

pub const QUEUE: &str = "notifications";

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
        let id = store::insert(tx, user_id, notification, snoozed_from).await?;
        for channel in Channel::ALL {
            if !settings::wanted(tx, user_id, kind, channel).await? {
                continue;
            }
            store::add_delivery(tx, id, channel).await?;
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
        let Some(delivery) = store::delivery(&self.db, notification_id, channel).await? else {
            // The user was deleted meanwhile.
            return Ok(false);
        };
        if delivery.delivered_at.is_some() {
            return Ok(false);
        }
        // Turned off since it was created: drop the delivery.
        let notification = delivery.content.0;
        let wanted = delivery.channel_enabled.unwrap_or(true)
            && delivery
                .kind_enabled
                .unwrap_or(notification.kind().on_by_default());
        if !wanted {
            store::drop_delivery(&self.db, notification_id, channel).await?;
            return Ok(false);
        }

        let transport = self
            .transports
            .iter()
            .find(|t| t.channel() == channel)
            .with_context(|| format!("no transport for channel {}", channel.as_str()))?;
        let to = Recipient {
            user_id: delivery.user_id,
            email: delivery.email,
            unit_system: delivery.unit_system,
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

        store::set_delivered(&self.db, notification_id, channel).await?;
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
        WorkerTimeout::After(std::time::Duration::from_mins(2))
    }

    async fn work(&self, _context: WorkContext, job: Job<Deliver>) -> anyhow::Result<WorkOutcome> {
        let Deliver {
            notification_id,
            channel,
        } = job.args;
        if let Err(err) = self.notifier.deliver(notification_id, channel).await {
            let error = format!("{err:#}");
            store::set_error(&self.notifier.db, notification_id, channel, &error).await?;
            return Err(err);
        }
        Ok(WorkOutcome::Complete)
    }
}
