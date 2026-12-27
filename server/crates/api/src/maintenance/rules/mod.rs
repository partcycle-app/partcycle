//! Service rules: recurring maintenance such as "wax the chain every 500 km",
//! due at whichever interval (distance, moving time, days) is reached first.
//!
//! A rule counts from the latest service of its kind on the component. Before
//! the first one it counts everything the component has been through, or from
//! `starts_at` on if the user gave one. Usage since then is computed
//! on read like all usage (see [`crate::components::usage`]): the rides of whichever bike
//! the component hung on, through any number of mount levels.
//!
//! The active intervals are the manufacturer's, PartCycle's or the user's own
//! (see [`options`]). The rule keeps its own copy, so new guidance never
//! moves it by itself.
//!
//! A user who inspected a part and found it still fine can push a rule's
//! due point back for the current cycle (see [`crate::maintenance::deferrals`]); the
//! extensions are added to the intervals until the next service.

pub(crate) mod as_of;
mod http;
pub mod options;
pub mod store;
pub mod templates;

pub use http::router;
pub(super) use http::{MAX_RULES, RuleFields};
