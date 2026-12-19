//! Mapping the bikes of an import source (a Strava export, a linked
//! account) to the user's bikes: the same request shape for every source.

use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

/// What to do with the rides of one of the source's bikes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MappingAction {
    /// Put them on the existing bike `bike_id`.
    Assign,
    /// Create a bike from what the source knows (name, brand, model) and
    /// put them on it.
    Create,
    /// Leave them without a bike.
    Unassigned,
}

/// Where the rides of one of the source's bikes go.
#[derive(Debug, Deserialize, ToSchema)]
pub struct BikeMapping {
    /// `key` of the bike as the source lists it (the Strava import's
    /// `summary.bikes`, a connection's `gear`).
    pub key: String,
    pub action: MappingAction,
    /// With `assign`: the app bike.
    #[serde(default)]
    pub bike_id: Option<Uuid>,
    /// With `create`: create the bike retired (for bikes that are gone).
    #[serde(default)]
    pub retired: bool,
}
