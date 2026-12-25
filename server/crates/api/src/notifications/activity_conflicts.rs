//! Rides a background import parked because they overlap rides the user
//! already has (see [`crate::activities::conflicts`]). Only what happened; each channel
//! shapes its own text from it.

use domain::{activity::Source, timestamp::Timestamp};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// New entries in the user's `/v1/activity-conflicts`, all from one import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ActivityConflicts {
    /// Where the rides came from.
    pub source: Source,
    pub items: Vec<ConflictItem>,
}

/// One parked ride.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ConflictItem {
    /// The entry in `/v1/activity-conflicts`.
    pub conflict_id: Uuid,
    pub name: Option<String>,
    pub started_at: Timestamp,
    /// Metres.
    pub distance: i64,
}
