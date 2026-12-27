//! Maintenance: what was done, what was measured and what is due.
//!
//! - [`services`]: maintenance done on a bike or component.
//! - [`measurements`]: measured wear.
//! - [`rules`]: recurring maintenance with its state, and templates for it.
//! - `new_part`: creating a part, with its rules.
//! - [`deferrals`]: pushing a rule back after checking the part.
//! - [`reminders`]: telling users about rules that became due.
//! - [`wear_alerts`]: telling users about parts measured worn out.

pub mod deferrals;
pub mod measurements;
mod new_part;
pub mod reminders;
pub mod rules;
pub mod services;
pub mod wear_alerts;

use utoipa_axum::router::OpenApiRouter;

use crate::AppState;

pub fn router() -> OpenApiRouter<AppState> {
    services::router()
        .merge(measurements::router())
        .merge(rules::router())
        .merge(deferrals::router())
        .merge(new_part::router())
}
