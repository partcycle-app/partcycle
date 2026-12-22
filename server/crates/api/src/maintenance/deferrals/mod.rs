//! "Checked, still fine": pushing a service rule's due point back after the
//! user inspected the part.
//!
//! A deferral adds to the rule's intervals until the next service of its
//! kind starts a new cycle; the intervals themselves stay. It is stored as
//! an inspection of the component with the usage seen at that point, so it
//! shows in the component's history and can later refine intervals.
//!
//! Whether a rule may be deferred depends on its kind (see
//! [`domain::rule::DeferralPolicy`]): parts whose wear is measured objectively get a
//! measurement instead, and safety-relevant work can be pushed back by at
//! most half of each interval per cycle.

mod http;
pub mod store;

pub use http::router;
