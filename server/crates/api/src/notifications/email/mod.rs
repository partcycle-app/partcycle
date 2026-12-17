//! The email channel: renders each kind of notification as a plain-text
//! email of its own (one module per kind) and sends it with the [`Mailer`].

mod service_due;

use uuid::Uuid;

use super::{Channel, Notification, Recipient, Transport};
use crate::mail::{Email, Mailer};

/// Sends notifications as email.
#[derive(Clone)]
pub struct EmailTransport {
    mailer: Mailer,
}

impl EmailTransport {
    pub fn new(mailer: Mailer) -> Self {
        Self { mailer }
    }
}

/// Subject and plain-text body of a notification email.
struct Mail {
    subject: String,
    body: String,
}

impl Transport for EmailTransport {
    fn channel(&self) -> Channel {
        Channel::Email
    }

    async fn send(
        &self,
        id: Uuid,
        to: &Recipient,
        notification: &Notification,
    ) -> anyhow::Result<()> {
        let Mail { subject, body } = match notification {
            Notification::ServiceDue(due) => service_due::mail(due),
        };
        self.mailer
            .send(Email {
                to: to.email.clone(),
                subject,
                body,
                // Stable Message-ID, so a resend after a crash is a duplicate.
                id: Some(id),
            })
            .await
    }
}

/// Text for a header or one line: no line breaks or other control
/// characters.
fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}
