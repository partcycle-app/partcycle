//! Applying an import: creates or maps the bikes and stores the rides.

use std::collections::{HashMap, HashSet};

use domain::activity::Source;
use import::strava::{ExportBike, ExportRide};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, types::Json as SqlJson};
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use super::store::{self, ImportStatus};
use crate::{
    activities::{
        conflicts::store as conflicts,
        store::{self as activities, NewActivity},
        timeline::{Placement, Timeline},
    },
    bikes::{
        mapping::{self, BikeMapping, ImportedBike, MappingAction},
        store as bikes,
    },
    error::ApiError,
    fields::{MAX_NAME_LEN, saturating_i64},
};

#[derive(Debug, Deserialize, ToSchema)]
pub(super) struct ApplyStravaImport {
    /// One entry per Strava bike that has rides; bikes without rides may be
    /// listed to create them anyway.
    bikes: Vec<BikeMapping>,
    /// Bike for rides that had no gear in Strava; absent or `null`: none.
    #[serde(default)]
    without_gear: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub(super) struct MappedBike {
    key: String,
    /// The app bike the rides went to, `null` if unassigned.
    bike_id: Option<Uuid>,
    /// Whether the bike was created by this import.
    created: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub(super) struct StravaImportResult {
    /// Rides stored.
    created: usize,
    /// Rides skipped because they were already there.
    duplicates: usize,
    /// Rides that overlap other activities, now in `/v1/activity-conflicts`.
    conflicts: usize,
    bikes: Vec<MappedBike>,
}

/// Applies import `id` with the user's mapping and removes it.
pub(super) async fn apply(
    tx: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    req: &ApplyStravaImport,
) -> Result<StravaImportResult, ApiError> {
    let row = store::lock(tx, user_id, id).await?;
    let (ImportStatus::Ready, Some(SqlJson(bikes)), Some(SqlJson(rides))) =
        (row.status, row.bikes, row.rides)
    else {
        return Err(ApiError::conflict("import_not_ready"));
    };

    // Validate the mapping against the export.
    let known: HashMap<&str, &ExportBike> = bikes.iter().map(|b| (b.key.as_str(), b)).collect();
    let mapped_keys = mapping::check(tx, user_id, &known, &req.bikes).await?;
    if rides
        .iter()
        .filter_map(|r| r.gear.as_deref())
        .any(|g| !mapped_keys.contains(g))
    {
        return Err(ApiError::invalid("missing_bike_mapping"));
    }
    bikes::check_bike(tx, user_id, req.without_gear).await?;

    // Bikes: create or remember the Strava gear id on the mapped bike.
    let mut target: HashMap<String, Option<Uuid>> = HashMap::new();
    let mut mapped = Vec::new();
    let mut new_active: Vec<(Uuid, OffsetDateTime)> = Vec::new();
    for m in &req.bikes {
        let export = known[m.key.as_str()];
        let mine = rides.iter().filter(|r| r.gear.as_ref() == Some(&m.key));
        let last = mine
            .clone()
            .map(|r| r.started_at)
            .max()
            .unwrap_or(OffsetDateTime::UNIX_EPOCH);
        let bike_id = match m.action {
            MappingAction::Unassigned => None,
            MappingAction::Assign => m.bike_id,
            MappingAction::Create => {
                let end_of_last_ride = mine
                    .map(|r| {
                        r.started_at
                            .saturating_add(Duration::saturating_seconds_f64(
                                r.elapsed_time.max(r.moving_time),
                            ))
                    })
                    .max();
                let retired_at = m.retired.then(|| {
                    end_of_last_ride.unwrap_or_else(OffsetDateTime::now_utc) + Duration::SECOND
                });
                let id = ImportedBike {
                    name: Some(&export.key),
                    brand: export.brand.as_deref(),
                    model: export.model.as_deref(),
                    retired_at,
                    bike_type: m.bike_type,
                }
                .create(tx, user_id)
                .await?;
                if retired_at.is_none() {
                    new_active.push((id, last));
                }
                Some(id)
            }
        };
        if let (Some(bike), Some(gear_id)) = (bike_id, &export.gear_id) {
            mapping::remember(tx, user_id, Source::Strava, gear_id, Some(bike)).await?;
        }
        target.insert(m.key.clone(), bike_id);
        mapped.push(MappedBike {
            key: m.key.clone(),
            bike_id,
            created: m.action == MappingAction::Create,
        });
    }

    // Rides, oldest first: duplicates are skipped, overlaps parked as conflicts.
    activities::lock_user(tx, user_id).await?;
    let mut timeline = Timeline::load(tx, user_id, Source::Strava).await?;
    let (mut created, mut parked, mut duplicates) = (Vec::new(), Vec::new(), 0);
    let mut ordered: Vec<&ExportRide> = rides.iter().collect();
    ordered.sort_by_key(|r| r.started_at);
    let mut seen = HashSet::new();
    for ride in ordered {
        // The same ride listed twice in the export.
        if !seen.insert(ride.external_id.as_str()) {
            duplicates += 1;
            continue;
        }
        let bike_id = match &ride.gear {
            Some(gear) => target[gear],
            None => req.without_gear,
        };
        // Rides that fail this were left out when the export was read.
        let new = to_activity(ride, bike_id).validated()?;
        match timeline.place(&new) {
            Placement::Duplicate => duplicates += 1,
            Placement::Overlap => parked.push(new),
            Placement::Free => {
                timeline.add(&new);
                created.push(new);
            }
        }
    }
    activities::insert_all(tx, user_id, &created).await?;
    conflicts::forget(tx, user_id, &created).await?;
    conflicts::park_all(tx, user_id, &parked).await?;

    if bikes::default_bike(tx, user_id).await?.is_none()
        && let Some((bike, _)) = new_active.iter().max_by_key(|(_, last)| *last)
    {
        bikes::set_default(tx, user_id, *bike, true).await?;
    }

    store::remove(tx, id).await?;
    Ok(StravaImportResult {
        created: created.len(),
        duplicates,
        conflicts: parked.len(),
        bikes: mapped,
    })
}

/// The activity a ride of an export becomes, not validated yet.
pub(super) fn to_activity(ride: &ExportRide, bike_id: Option<Uuid>) -> NewActivity {
    NewActivity {
        bike_id,
        r#type: activities::file_type(ride.r#type),
        name: ride
            .name
            .as_deref()
            .map(|n| n.trim().chars().take(MAX_NAME_LEN).collect()),
        // As precise as the database, so comparing them here gives the same.
        started_at: ride.started_at.truncate_to_microsecond(),
        distance: saturating_i64(ride.distance.round()),
        moving_time: saturating_i64(ride.moving_time.round()),
        elapsed_time: saturating_i64(ride.elapsed_time.max(ride.moving_time).round()),
        elevation_gain: ride.elevation_gain.map(|e| saturating_i64(e.round())),
        elevation_loss: ride.elevation_loss.map(|e| saturating_i64(e.round())),
        start: ride.start.map(Into::into),
        source: Source::Strava,
        external_id: Some(ride.external_id.clone()),
        source_gear_id: None,
        origin: None,
        device_name: None,
    }
}
