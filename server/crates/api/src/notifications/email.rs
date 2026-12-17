//! The email channel.

use uuid::Uuid;

use super::{Channel, Notification, Recipient, Transport};
use crate::mail::{Email, Mailer};

/// Sends notifications as plain-text email through the [`Mailer`].
#[derive(Clone)]
pub struct EmailTransport {
    mailer: Mailer,
}

impl EmailTransport {
    pub fn new(mailer: Mailer) -> Self {
        Self { mailer }
    }
}

impl Transport for EmailTransport {
    const CHANNEL: Channel = Channel::Email;

    async fn send(
        &self,
        id: Uuid,
        to: &Recipient,
        notification: &dyn Notification,
    ) -> anyhow::Result<()> {
        let content = notification.email();
        self.mailer
            .send(Email {
                to: to.email.clone(),
                subject: content.subject,
                body: content.body,
                // Stable Message-ID, so a resend after a crash is a duplicate.
                id: Some(id),
            })
            .await
    }
}
