//! Notifications to users, the same way for every channel.
//!
//! A [`Content`] is stored once with [`create`], in the transaction of the
//! change that causes it, together with one [`Deliver`] job per channel.
//! Each job renders the content for its channel, hands it over and marks
//! the delivery done. A job that runs again after a crash finds the mark
//! and sends nothing; only a crash between "accepted" and the mark repeats
//! a send, and for email the Message-ID, derived from the notification, lets
//! mail providers drop that copy.
//!
//! Email is the only channel so far. Push becomes another [`Channel`] with
//! its own render and transport; whoever creates a notification does not
//! change.

use riverqueue::{Job, JobArgs, WorkContext, WorkOutcome, Worker, WorkerTimeout};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction, types::Json as SqlJson};
use uuid::Uuid;

use crate::{
    PRODUCT_NAME,
    mail::{Email, Mailer},
};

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

/// What a notification says, apart from any channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Content {
    /// Service rules that became due.
    ServiceDue { items: Vec<DueItem> },
}

impl Content {
    pub fn kind(&self) -> Kind {
        match self {
            Self::ServiceDue { .. } => Kind::ServiceDue,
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

    /// Whether the kind is on, on every channel, until the user changes it.
    /// Things the user has to act on are; mere news is not.
    pub fn on_by_default(self) -> bool {
        match self {
            Self::ServiceDue | Self::ActivityConflicts => true,
            Self::ImportFinished => false,
        }
    }
}

/// Whether `user_id` wants notifications of `kind` on `channel`: the channel
/// and the kind on it must both be on. Channels are on unless the user
/// turned them off; kinds start at [`Kind::on_by_default`].
pub async fn wanted(
    db: &mut sqlx::PgConnection,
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

/// One due service rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DueItem {
    pub component: String,
    /// The bike the component hangs on, if any.
    pub bike: Option<String>,
    /// Service kind, e.g. `sealant_refresh`.
    pub kind: String,
    /// E.g. `520 of 500 km, 12 of 30 days since 1 Mar 2027`.
    pub details: String,
}

/// Stores a notification for `user_id` and queues its delivery on every
/// channel the user wants it on, inside `tx`: it goes out only if `tx`
/// commits. With no such channel it is stored but not sent.
pub async fn create(
    tx: &mut Transaction<'_, Postgres>,
    jobs: &riverqueue::Client,
    user_id: Uuid,
    content: &Content,
) -> anyhow::Result<Uuid> {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO notification (user_id, kind, content) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(user_id)
    .bind(content.kind().as_str())
    .bind(SqlJson(content))
    .fetch_one(&mut **tx)
    .await?;
    for channel in Channel::ALL {
        if !wanted(tx, user_id, content.kind(), channel).await? {
            continue;
        }
        sqlx::query("INSERT INTO notification_delivery (notification_id, channel) VALUES ($1, $2)")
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
    pub db: PgPool,
    pub mailer: Mailer,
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
        if let Err(err) = deliver(&self.db, &self.mailer, notification_id, channel).await {
            sqlx::query(
                "UPDATE notification_delivery SET error = $3
                 WHERE notification_id = $1 AND channel = $2",
            )
            .bind(notification_id)
            .bind(channel.as_str())
            .bind(format!("{err:#}"))
            .execute(&self.db)
            .await?;
            return Err(err);
        }
        Ok(WorkOutcome::Complete)
    }
}

/// Sends a notification on `channel` unless that happened already, or the
/// user has turned the channel or kind off since it was created (then the
/// delivery is dropped). Returns whether it sent it now.
pub async fn deliver(
    db: &PgPool,
    mailer: &Mailer,
    notification_id: Uuid,
    channel: Channel,
) -> anyhow::Result<bool> {
    let row: Option<(Uuid, String, SqlJson<Content>, Option<time::OffsetDateTime>)> =
        sqlx::query_as(
            "SELECT u.id, u.email, n.content, d.delivered_at
         FROM notification_delivery d
         JOIN notification n ON n.id = d.notification_id
         JOIN app_user u ON u.id = n.user_id
         WHERE d.notification_id = $1 AND d.channel = $2",
        )
        .bind(notification_id)
        .bind(channel.as_str())
        .fetch_optional(db)
        .await?;
    let Some((user_id, email, SqlJson(content), delivered_at)) = row else {
        // The user was deleted meanwhile.
        return Ok(false);
    };
    if delivered_at.is_some() {
        return Ok(false);
    }
    if !wanted(&mut *db.acquire().await?, user_id, content.kind(), channel).await? {
        sqlx::query(
            "DELETE FROM notification_delivery WHERE notification_id = $1 AND channel = $2",
        )
        .bind(notification_id)
        .bind(channel.as_str())
        .execute(db)
        .await?;
        return Ok(false);
    }

    match channel {
        Channel::Email => {
            let mut message = email_for(email, &content);
            message.id = Some(notification_id);
            mailer.send(message).await?;
        }
    }

    sqlx::query(
        "UPDATE notification_delivery SET delivered_at = now(), error = NULL
         WHERE notification_id = $1 AND channel = $2",
    )
    .bind(notification_id)
    .bind(channel.as_str())
    .execute(db)
    .await?;
    Ok(true)
}

/// The email for `content`, to `to`.
pub fn email_for(to: String, content: &Content) -> Email {
    match content {
        Content::ServiceDue { items } => service_due_email(to, items),
    }
}

/// Text for a header: no line breaks or other control characters.
fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn label(kind: &str) -> String {
    kind.replace('_', " ")
}

fn service_due_email(to: String, items: &[DueItem]) -> Email {
    let subject = match items {
        [one] => one_line(&format!(
            "Maintenance due: {} ({})",
            label(&one.kind),
            one.component
        )),
        many => format!("{} maintenance tasks due", many.len()),
    };
    let mut body = String::from("Hi,\n\n");
    body.push_str(if items.len() == 1 {
        "this maintenance is due:\n\n"
    } else {
        "these maintenance tasks are due:\n\n"
    });
    for item in items {
        let place = match &item.bike {
            Some(bike) => format!("{} on {}", item.component, bike),
            None => item.component.clone(),
        };
        body.push_str(&format!(
            "- {}: {}\n  {}\n",
            one_line(&place),
            label(&item.kind),
            item.details
        ));
    }
    body.push_str(&format!(
        "\nRecord the service in {PRODUCT_NAME} to reset the reminder. \
         You will not get another one for it until then.\n\
         To stop these emails for a rule, turn off its reminder in {PRODUCT_NAME}; \
         for all maintenance emails, change your notification settings.\n"
    ));
    Email {
        to,
        subject,
        body,
        id: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_item_names_it_in_the_subject() {
        let item = DueItem {
            component: "Front\ntyre".into(),
            bike: Some("Gravel".into()),
            kind: "sealant_refresh".into(),
            details: "35 of 30 days since 1 Mar 2027".into(),
        };
        let email = service_due_email("rider@example.com".into(), std::slice::from_ref(&item));
        assert_eq!(
            email.subject,
            "Maintenance due: sealant refresh (Front tyre)"
        );
        assert!(
            email
                .body
                .contains("- Front tyre on Gravel: sealant refresh\n  35 of 30 days")
        );

        let email = service_due_email("rider@example.com".into(), &[item.clone(), item]);
        assert_eq!(email.subject, "2 maintenance tasks due");
    }

    #[test]
    fn content_is_tagged_by_kind() {
        let content = Content::ServiceDue { items: vec![] };
        assert_eq!(
            serde_json::to_value(&content).unwrap(),
            serde_json::json!({"kind": "service_due", "items": []})
        );
    }
}
