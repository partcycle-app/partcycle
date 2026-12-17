//! The interface every channel implements, and the enum over all of them.

use std::future::Future;

use uuid::Uuid;

use super::{Channel, EmailTransport, Notification};

/// The user a notification goes to.
#[derive(Debug, Clone)]
pub struct Recipient {
    pub user_id: Uuid,
    pub email: String,
}

/// A channel that shapes notifications its own way and hands them over,
/// e.g. to a mail server or a push service.
pub trait Transport {
    /// The channel this transport serves.
    fn channel(&self) -> Channel;

    /// Sends `notification` (stored as `id`) to `to`. Called once per
    /// notification and channel, apart from retries after a crash or a
    /// failure, so a transport that can should let its receiver drop
    /// duplicates by `id`.
    fn send(
        &self,
        id: Uuid,
        to: &Recipient,
        notification: &Notification,
    ) -> impl Future<Output = anyhow::Result<()>> + Send;
}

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
    ) -> anyhow::Result<()> {
        match self {
            Self::Email(t) => t.send(id, to, notification).await,
        }
    }
}
