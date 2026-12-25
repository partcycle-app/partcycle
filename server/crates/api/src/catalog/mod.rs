//! The shared parts catalog: models and consumables with their subtype,
//! manufacturer part number, interface standards and default service
//! intervals, plus generic entries such as "Generic 6902 cartridge bearing".
//!
//! Read-only for now. Interfaces are recorded so a compatibility check can
//! follow; nothing compares them yet.

pub mod builds;
mod http;
pub mod store;

pub use http::router;
