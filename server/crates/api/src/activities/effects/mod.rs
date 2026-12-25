//! What a ride did to the parts of its bike: the usage each part counted
//! and its service rules before and after the ride.
//!
//! Computed on read like all usage, as of the ride: the parts mounted when
//! it started, the cycle each rule was in then and the deferrals made by
//! then. Intervals are today's, earlier ones are not kept.

mod http;
mod store;

pub use http::router;
