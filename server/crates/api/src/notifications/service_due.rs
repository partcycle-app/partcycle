//! Service rules that became due (see [`crate::reminders`]). Only what
//! happened; each channel shapes its own text from it.

use serde::{Deserialize, Serialize};

/// One or more service rules of a user that became due.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceDue {
    pub items: Vec<DueItem>,
}

/// One due service rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DueItem {
    pub component: String,
    /// The bike the component hangs on, if any.
    pub bike: Option<String>,
    /// Service kind, e.g. `sealant_refresh`.
    pub kind: String,
    /// E.g. `520 of 500 km, 12 of 30 days since 1 Mar 2027`, in the user's
    /// unit system.
    pub details: String,
}
