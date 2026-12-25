//! Services: maintenance done on a component at a point in time, e.g. waxing
//! a chain. Service rules count from the latest service of their kind (see
//! [`crate::maintenance::rules`]).

mod http;
pub mod store;

pub use http::router;
