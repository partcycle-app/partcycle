//! Bikes: components of type `bike`, the roots of the mount tree.
//!
//! Activities are assigned to bikes. A bike's detail response carries the
//! tree of currently mounted components with their usage, so a bike screen
//! needs a single call.

pub mod build;
mod http;
pub mod log;
pub mod mapping;
mod retire;
pub mod store;

pub use http::router;
