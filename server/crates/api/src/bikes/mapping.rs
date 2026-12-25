//! Mapping the bikes of an import source (a Strava export, a linked
//! account) to the user's bikes: the same request shape for every source.

use std::collections::{HashMap, HashSet};

use domain::{
    activity::Source,
    part::{BikeType, ComponentType},
};
use serde::Deserialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    bikes::store::{check_bike, set_type},
    components::fields::{Fields, NewFields},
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
    /// With `create`: the type of the new bike, as no source tells it.
    /// Absent or `null`: not set, to be picked later.
    #[serde(default)]
    pub bike_type: Option<BikeType>,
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
        if m.bike_type.is_some() && m.action != MappingAction::Create {
            return Err(ApiError::invalid("invalid_body"));
        }
        match (m.action, m.bike_id) {
            (MappingAction::Assign, None) => return Err(ApiError::invalid("invalid_body")),
            (MappingAction::Assign, bike) => {
                check_bike(&mut *db, user_id, bike).await?;
            }
            (_, Some(_)) => return Err(ApiError::invalid("invalid_body")),
            _ => {}
        }
    }
    Ok(seen)
}

/// A bike to be created here: what the source knows and the user picked.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ImportedBike<'a> {
    pub name: Option<&'a str>,
    pub brand: Option<&'a str>,
    pub model: Option<&'a str>,
    pub retired_at: Option<OffsetDateTime>,
    pub bike_type: Option<BikeType>,
}

impl ImportedBike<'_> {
    /// Creates the bike. Texts longer than ours are cut;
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
        set_type(&mut *db, id, self.bike_type).await?;
        Ok(id)
    }
}

/// The user's bikes by the gear ids of `source`.
pub(crate) async fn by_gear(
    db: &mut PgConnection,
    user_id: Uuid,
    source: Source,
) -> sqlx::Result<HashMap<String, Uuid>> {
    let rows: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT gear_id, bike_id FROM gear_mapping WHERE user_id = $1 AND source = $2",
    )
    .bind(user_id)
    .bind(source)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Remembers which bike a gear of `source` stands for; `None` forgets it.
pub(crate) async fn remember(
    db: &mut PgConnection,
    user_id: Uuid,
    source: Source,
    gear_id: &str,
    bike_id: Option<Uuid>,
) -> sqlx::Result<()> {
    let query = match bike_id {
        Some(bike_id) => sqlx::query(
            "INSERT INTO gear_mapping (user_id, source, gear_id, bike_id) VALUES ($1, $2, $3, $4)
             ON CONFLICT (user_id, source, gear_id) DO UPDATE SET bike_id = EXCLUDED.bike_id",
        )
        .bind(user_id)
        .bind(source)
        .bind(gear_id)
        .bind(bike_id),
        None => sqlx::query(
            "DELETE FROM gear_mapping WHERE user_id = $1 AND source = $2 AND gear_id = $3",
        )
        .bind(user_id)
        .bind(source)
        .bind(gear_id),
    };
    query.execute(db).await?;
    Ok(())
}
