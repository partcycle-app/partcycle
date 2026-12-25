//! Mounts: a component hangs on another component for a time interval.
//!
//! Nesting (cassette on rear wheel on bike) and rotation (a wheel moving
//! between bikes, chains taking turns) are the same mechanism. The database
//! rejects overlapping mounts and double-booked slots; this module adds the
//! checks it cannot express: ownership, that the slot exists on the parent's
//! type and takes the child's type (table `slot`), retired components and
//! cycles.
//!
//! Besides plain CRUD on `/v1/mounts` (to record or correct history), the
//! actions `mount`, `unmount`, `replace` and `disassemble` on a component
//! cover the everyday cases in one transaction each. An unmounted component
//! is "in stock"; whatever hangs on it comes along. Moving a part to another
//! bike is `unmount` and `mount`, both may use the same time: intervals are
//! half-open, so a ride at exactly that time counts once, for the new place.

mod http;
pub mod store;

pub use http::router;
pub(crate) use store::{Planned, close_all, insert, mount};
