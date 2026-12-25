//! The interface every channel implements.

use std::future::Future;

use uuid::Uuid;

use super::content::{Channel, Notification};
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
    /// Lets whoever holds it act on this notification without a session,
    /// e.g. from a link in an email: turn its kind off on the channel
    /// (`POST /v1/notifications/{id}/unsubscribe`) and, if `snoozable`, put
    /// it off (`POST /v1/notifications/{id}/snooze`).
    pub token: Option<String>,
    /// Whether the kind can be put off until later.
    pub snoozable: bool,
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
