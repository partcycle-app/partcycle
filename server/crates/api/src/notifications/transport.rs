//! The interface every channel implements, and the enum over all of them.

use std::future::Future;

use uuid::Uuid;

use super::{Channel, EmailTransport, Notification};
use crate::auth::UnitSystem;

/// The user a notification goes to.
#[derive(Debug, Clone)]
pub struct Recipient {
    pub user_id: Uuid,
    pub email: String,
    /// How the user wants distances shown in texts.
    pub unit_system: UnitSystem,
}

/// Actions a channel can offer with a notification, channel-free.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Actions {
    /// Lets whoever holds it put this notification off until later without
    /// a session, e.g. from a link in an email (see
    /// `POST /v1/notifications/{id}/snooze`). `None` if the kind cannot be
    /// snoozed.
    pub snooze_token: Option<String>,
}

/// A channel that shapes notifications its own way and hands them over,
/// e.g. to a mail server or a push service.
pub trait Transport {
    /// The channel this transport serves.
    fn channel(&self) -> Channel;

    /// Sends `notification` (stored as `id`) to `to`, offering `actions`
    /// where the channel can. Called once per
    /// notification and channel, apart from retries after a crash or a
    /// failure, so a transport that can should let its receiver drop
    /// duplicates by `id`.
    fn send(
        &self,
        id: Uuid,
        to: &Recipient,
        notification: &Notification,
        actions: &Actions,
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
        actions: &Actions,
    ) -> anyhow::Result<()> {
        match self {
            Self::Email(t) => t.send(id, to, notification, actions).await,
        }
    }
}
