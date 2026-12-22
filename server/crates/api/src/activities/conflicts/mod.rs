//! The "to resolve" list: imported rides that overlap existing activities
//! without being the same ride.
//!
//! Imports never ask per ride. A conflicting ride is parked in
//! `activity_conflict` and the user decides later: keep it (it replaces the
//! activities it overlaps) or drop it.

mod http;
pub mod store;

pub use http::router;
