//! Service rules that became due (see [`crate::reminders`]). Only what
//! happened; each channel shapes its own text from it.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// One or more service rules of a user that became due.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ServiceDue {
    pub items: Vec<DueItem>,
}

/// One due service rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DueItem {
    /// The rule, to look at it again when the user snoozed the reminder.
    /// Missing in reminders from before snoozing existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<Uuid>,
    pub component: String,
    /// The bike the component hangs on, if any.
    pub bike: Option<String>,
    /// Service kind, e.g. `sealant_refresh`.
    pub kind: String,
    /// E.g. `520 of 500 km, 12 of 30 days since 1 Mar 2027`, in the user's
    /// unit system.
    pub details: String,
}
