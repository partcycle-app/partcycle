//! A long-running import finished reading (see [`crate::strava_imports`]).
//! News only: nothing to snooze. Each channel shapes its own text from it.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// An import that is ready to apply or failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ImportFinished {
    /// The import, e.g. in `/v1/strava-imports/{id}`.
    pub import_id: Uuid,
    pub source: ImportSource,
    pub outcome: ImportOutcome,
}

/// What was imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportSource {
    /// A Strava bulk export.
    StravaExport,
}

/// How reading it ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ImportOutcome {
    /// Read: the user can now map the bikes and apply it.
    Ready {
        /// Bikes found in it.
        bikes: i64,
        /// Rides found in it.
        rides: i64,
    },
    /// Could not be read; `error` is the import's error code.
    Failed { error: String },
}
