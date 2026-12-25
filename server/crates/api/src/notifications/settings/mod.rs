//! Which channels a user gets notifications on: a switch per channel (e.g.
//! no email at all) and one per kind and channel (e.g. no `service_due`
//! emails). A notification goes out on a channel only if both are on.
//!
//! Channels are on by default; each kind has its own default
//! ([`Kind::on_by_default`](super::Kind::on_by_default): on for things to act on, off for mere news).
//! Only changes are stored, so a new kind or channel starts at its default
//! for everyone. A setting set to `null` goes back to the default.

mod http;
mod store;

pub use http::router;
pub(super) use store::set_kind;
pub use store::wanted;
