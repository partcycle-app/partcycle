//! Activities: one slim summary per ride.
//!
//! Only what usage and wear weighting need is stored: start time, distance,
//! moving time, elevation gain and loss, type, bike, start point and where
//! the ride came from. Tracks, streams and source files are never kept. Usage of bikes and
//! components is computed from these rows on read (see [`crate::components::usage`]).
//!
//! A user's activities never overlap in time: one person rides one bike at a
//! time. A new activity that overlaps another is either the same ride
//! recorded twice ([`store::Clash::Duplicate`], nearly identical) or a conflict the
//! user has to resolve ([`store::Clash::Overlap`]).
//!
//! - `http`, [`store`]: rides one by one.
//! - [`timeline`]: comparing many rides with the stored ones.
//! - [`upload`]: rides from FIT, GPX and TCX files.
//! - [`conflicts`]: imported rides that overlap others and wait for the user.
//! - [`effects`]: what a ride did to the parts of its bike.

pub mod conflicts;
pub mod effects;
mod http;
pub mod store;
pub mod timeline;
pub mod upload;

use utoipa_axum::router::OpenApiRouter;

use crate::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    http::router()
        .merge(upload::router())
        .merge(conflicts::router())
        .merge(effects::router())
}
