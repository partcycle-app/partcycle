//! Mapping the bikes of an import source (a Strava export, a linked
//! account) to the user's bikes: the same request shape for every source.

use std::collections::{HashMap, HashSet};

use domain::part::ComponentType;
use serde::Deserialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    activities,
    components::{Fields, NewFields},
    error::ApiError,
    fields::MAX_NAME_LEN,
};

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

/// Checks the mappings of a request against the bikes the source has
/// (`known`, by key) and the user's own. Returns the mapped keys.
pub(crate) async fn check<'a, B: Sync>(
    db: &mut PgConnection,
    user_id: Uuid,
    known: &HashMap<&str, B>,
    mappings: &'a [BikeMapping],
) -> Result<HashSet<&'a str>, ApiError> {
    let mut seen = HashSet::new();
    for m in mappings {
        if !known.contains_key(m.key.as_str()) {
            return Err(ApiError::invalid("unknown_bike_key"));
        }
        if !seen.insert(m.key.as_str()) {
            return Err(ApiError::invalid("duplicate_bike_key"));
        }
        match (m.action, m.bike_id) {
            (MappingAction::Assign, None) => return Err(ApiError::invalid("invalid_body")),
            (MappingAction::Assign, bike) => {
                activities::check_bike(&mut *db, user_id, bike).await?;
            }
            (_, Some(_)) => return Err(ApiError::invalid("invalid_body")),
            _ => {}
        }
    }
    Ok(seen)
}

/// What a source knows about a bike that is to be created here.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ImportedBike<'a> {
    pub name: Option<&'a str>,
    pub brand: Option<&'a str>,
    pub model: Option<&'a str>,
    pub retired_at: Option<OffsetDateTime>,
}

impl ImportedBike<'_> {
    /// Creates the bike with a bike profile. Texts longer than ours are cut;
    /// one without a name is called "Bike".
    pub async fn create(self, db: &mut PgConnection, user_id: Uuid) -> Result<Uuid, ApiError> {
        let short = |s: &str| s.trim().chars().take(MAX_NAME_LEN).collect::<String>();
        let fields = Fields::from_new(NewFields {
            name: self
                .name
                .map(short)
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "Bike".to_owned()),
            brand: self.brand.map(short),
            model: self.model.map(short),
            purchased_at: None,
            price: None,
            initial_distance: 0,
            initial_moving_time: 0,
            notes: None,
        })?;
        let id = fields
            .insert(&mut *db, user_id, ComponentType::Bike, None)
            .await?;
        sqlx::query("UPDATE component SET retired_at = $2 WHERE id = $1")
            .bind(id)
            .bind(self.retired_at)
            .execute(&mut *db)
            .await?;
        sqlx::query("INSERT INTO bike_profile (component_id, is_default) VALUES ($1, false)")
            .bind(id)
            .execute(&mut *db)
            .await?;
        Ok(id)
    }
}
