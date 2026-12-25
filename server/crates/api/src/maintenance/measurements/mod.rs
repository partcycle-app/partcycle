//! Measurements: measured wear values of components, e.g. chain elongation.
//! One taken while servicing can be recorded with the service in the same
//! request (see [`crate::maintenance::services`]).

mod http;
pub mod store;

pub use http::router;
