//! Notifications to users, the same way for every kind and channel.
//!
//! - [`Notification`] says what happened, without any channel in mind: one
//!   variant per kind, with its data in a module of its own (e.g.
//!   [`service_due`]).
//! - A channel implements [`Transport`]: it shapes each kind its own way
//!   and hands it over, e.g. [`EmailTransport`] with one email module per
//!   kind. Push becomes another transport and a variant of
//!   [`AnyTransport`]; creating and delivering never name a channel.
//! - [`Notifier::create`] stores a notification once, in the transaction of
//!   the change that causes it, together with one [`Deliver`] job per
//!   channel the user wants it on. Each job calls [`Notifier::deliver`],
//!   which hands it to that channel's transport and marks the delivery done.
//!
//! "Remind me later" ([`snooze`]) puts a notification off until a later
//! time; then it comes again as a new notification made from the current
//! state, if it still applies. Channels only offer the action (a link in an
//! email, later a push action) through [`Actions`].
//!
//! A job that runs again after a crash finds the mark and sends nothing;
//! only a crash between "accepted" and the mark repeats a send, which the
//! transport can let its receiver drop by the notification's id (for email,
//! the Message-ID).

pub mod activity_conflicts;
mod channels;
mod content;
pub mod email;
mod http;
pub mod import_finished;
mod notifier;
pub mod part_worn;
pub mod service_due;
mod settings;
pub mod snooze;
pub mod store;
mod transport;

use utoipa_axum::router::OpenApiRouter;

pub use self::{
    activity_conflicts::ActivityConflicts,
    channels::AnyTransport,
    content::{Channel, Kind, Notification},
    email::EmailTransport,
    import_finished::ImportFinished,
    notifier::{Deliver, DeliverWorker, Notifier, QUEUE},
    part_worn::PartWorn,
    service_due::ServiceDue,
    transport::{Actions, Recipient, Transport},
};
use crate::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    settings::router().merge(http::router())
}
