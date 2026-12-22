//! All channels as one type.

use uuid::Uuid;

use super::{
    content::{Channel, Notification},
    email::EmailTransport,
    transport::{Actions, Recipient, Transport},
};

/// Every transport, as one type (enum dispatch instead of trait objects).
/// A new channel adds a variant here and nothing else in the core.
#[derive(Clone)]
pub enum AnyTransport {
    Email(EmailTransport),
}

impl From<EmailTransport> for AnyTransport {
    fn from(t: EmailTransport) -> Self {
        Self::Email(t)
    }
}

impl Transport for AnyTransport {
    fn channel(&self) -> Channel {
        match self {
            Self::Email(t) => t.channel(),
        }
    }

    async fn send(
        &self,
        id: Uuid,
        to: &Recipient,
        notification: &Notification,
        actions: &Actions,
    ) -> anyhow::Result<()> {
        match self {
            Self::Email(t) => t.send(id, to, notification, actions).await,
        }
    }
}
