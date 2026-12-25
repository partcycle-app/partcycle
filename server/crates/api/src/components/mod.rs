//! Components: every part that can be mounted, including bikes and wheels.
//!
//! - `http`: the endpoints, [`store`]: loading and changing components.
//!   Every area is split like this; SQL stays out of `http`.
//! - [`fields`]: the editable fields bikes and other components share.
//! - [`types`]: the component type catalog.
//! - [`mounts`]: which component hangs where and when.
//! - [`usage`]: distance and time ridden, computed on read, never stored.
//! - [`wear`]: how far a part has worn, from its measurements.

pub mod fields;
mod http;
pub mod mounts;
pub mod store;
pub mod types;
pub mod usage;
pub mod wear;

pub use http::router;
