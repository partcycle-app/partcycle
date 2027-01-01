//! "Sounds dry": the user hears that a chain needs wax before its rule says
//! so.
//!
//! The rule is due from then on, until the next service of its kind; its
//! interval stays. The note keeps the usage seen at that point, which says how
//! long the wax really lasted and can later refine intervals.

mod http;
pub mod store;

pub use http::router;
