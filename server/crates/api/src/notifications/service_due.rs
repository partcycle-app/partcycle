//! Service rules that became due (see [`crate::maintenance::reminders`]). Only what
//! happened, as data; each channel shapes its own text from it, in the
//! user's language and units.

use domain::{service::ServiceKind, timestamp::Timestamp};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// One or more service rules of a user that became due.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ServiceDue {
    pub items: Vec<DueItem>,
}

/// One due service rule and how far it got, like the rule's `status` at
/// the time. Intervals include deferrals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DueItem {
    /// The rule; snooze it alone with this id.
    pub rule_id: Uuid,
    pub component_id: Uuid,
    /// The component's name.
    pub component: String,
    /// The name of the bike the component hangs on, if any.
    pub bike: Option<String>,
    pub kind: ServiceKind,
    /// Since when the rule counts (its latest service, else `starts_at`).
    pub counted_from: Timestamp,
    /// Metres ridden since `counted_from`.
    pub distance: i64,
    /// Seconds ridden since `counted_from`.
    pub moving_time: i64,
    /// Whole days since `counted_from`.
    pub days: i64,
    /// Metres, with deferrals.
    pub interval_distance: Option<i64>,
    /// Seconds, with deferrals.
    pub interval_moving_time: Option<i64>,
    /// Days, with deferrals.
    pub interval_days: Option<i64>,
}
