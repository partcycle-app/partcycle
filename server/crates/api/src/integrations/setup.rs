//! After linking: mapping the provider's bikes to ours.

use std::collections::HashMap;

use domain::activity::Provider;
use serde::Deserialize;
use sqlx::{Postgres, Transaction};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    provider::RemoteBike,
    store::{self, Connection},
    sync::IntegrationSync,
};
use crate::{
    activities::store as activities,
    bikes::{
        mapping::{self, BikeMapping, ImportedBike, MappingAction},
        store as bikes,
    },
    error::ApiError,
    fields::Day,
};

#[derive(Debug, Deserialize, ToSchema)]
pub(super) struct Setup {
    /// The provider's bikes not listed keep their current mapping (none at
    /// first: their rides stay unassigned).
    bikes: Vec<BikeMapping>,
    /// Bike for rides without gear at the provider; `null`: unassigned.
    #[serde(default)]
    without_gear: Option<Uuid>,
    /// First day to import; absent or `null`: everything the provider has.
    #[serde(default)]
    history_from: Option<Day>,
}

/// Saves the mapping, moves the rides along and queues a full sync.
pub(super) async fn setup(
    tx: &mut Transaction<'_, Postgres>,
    jobs: &riverqueue::Client,
    provider: Provider,
    user_id: Uuid,
    req: &Setup,
) -> Result<Connection, ApiError> {
    let source = provider.source();
    activities::lock_user(tx, user_id).await?;
    let (gear, old_without_gear) = store::lock_mapping(tx, provider, user_id)
        .await?
        .ok_or_else(ApiError::not_found)?;

    let known: HashMap<&str, &RemoteBike> = gear.iter().map(|g| (g.id.as_str(), g)).collect();
    mapping::check(tx, user_id, &known, &req.bikes).await?;
    bikes::check_bike(tx, user_id, req.without_gear).await?;

    let old = mapping::by_gear(tx, user_id, source).await?;
    for m in &req.bikes {
        let bike_id = match m.action {
            MappingAction::Unassigned => None,
            MappingAction::Assign => m.bike_id,
            MappingAction::Create => {
                let bike = ImportedBike {
                    name: known[m.key.as_str()].name.as_deref(),
                    brand: None,
                    model: None,
                    retired_at: m.retired.then(OffsetDateTime::now_utc),
                    bike_type: m.bike_type,
                };
                Some(bike.create(tx, user_id).await?)
            }
        };
        mapping::remember(tx, user_id, source, &m.key, bike_id).await?;
        // Rides still where the old mapping put them follow the new one.
        let from = old.get(&m.key).copied();
        store::move_rides(tx, provider, user_id, Some(&m.key), from, bike_id).await?;
    }
    store::move_rides(
        tx,
        provider,
        user_id,
        None,
        old_without_gear,
        req.without_gear,
    )
    .await?;
    let history_from = req.history_from.as_ref().map(|d| d.0);
    store::activate(tx, provider, user_id, history_from, req.without_gear).await?;
    jobs.insert(IntegrationSync {
        provider,
        user_id,
        full: true,
    })
    .tx(&mut *tx)
    .await
    .map_err(|err| ApiError::Internal(anyhow::anyhow!(err)))?;
    let connection = store::load(tx, provider, user_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("connection vanished"))?;
    Ok(connection)
}
