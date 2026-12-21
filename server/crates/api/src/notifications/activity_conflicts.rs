//! Rides a background import parked because they overlap rides the user
//! already has (see [`crate::conflicts`]). Only what happened; each channel
//! shapes its own text from it.

use domain::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::activities::Source;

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

/// The items of `conflicts` that still wait for the user (limited to
/// `only` if given), or `None` if none does.
pub async fn still_open(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    conflicts: &ActivityConflicts,
    only: Option<&[Uuid]>,
) -> sqlx::Result<Option<ActivityConflicts>> {
    let wanted: Vec<Uuid> = conflicts
        .items
        .iter()
        .map(|i| i.conflict_id)
        .filter(|id| only.is_none_or(|only| only.contains(id)))
        .collect();
    let open: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM activity_conflict WHERE user_id = $1 AND id = ANY($2)")
            .bind(user_id)
            .bind(&wanted)
            .fetch_all(&mut **tx)
            .await?;
    let items: Vec<ConflictItem> = conflicts
        .items
        .iter()
        .filter(|i| open.contains(&i.conflict_id))
        .cloned()
        .collect();
    Ok((!items.is_empty()).then_some(ActivityConflicts {
        source: conflicts.source,
        items,
    }))
}
