//! The rules of bike maintenance: which parts, services and measurements
//! there are, when a service is due and when a part is worn.
//!
//! Everything here is pure: values in, values out, no queries, no HTTP, no
//! clock (callers pass `now`). The types carry their serde, sqlx and OpenAPI
//! names as derives, so each vocabulary is defined once and the `api` crate
//! needs no copies of it.

// The numbers and dates come from users, so overflow is a case to handle.
#![cfg_attr(not(test), warn(clippy::arithmetic_side_effects))]
#![cfg_attr(
    test,
    allow(
        clippy::float_cmp,
        reason = "tests compare values that compute exactly"
    )
)]

pub mod activity;
pub mod deferral;
pub mod error;
pub mod guidance;
pub mod measurement;
pub mod part;
pub mod ride;
pub mod rule;
pub mod service;
pub mod timestamp;
