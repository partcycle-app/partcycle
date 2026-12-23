//! What the user sees of an import before applying it: the bikes in the
//! export, how many rides are new, and which bikes of ours fit.

use std::collections::HashSet;

use domain::{activity::Source, ride::RideSpan, timestamp::Timestamp};
use import::strava::{ExportBike, ExportRide};
use serde::Serialize;
use sqlx::{PgConnection, types::Json as SqlJson};
use time::Duration;
use utoipa::ToSchema;
use uuid::Uuid;

use super::store::{ImportRow, ImportStatus};
use crate::{bikes::mapping, error::ApiError, fields::saturating_i64};

/// A bike as it appears in the export.
#[derive(Debug, Serialize, ToSchema)]
pub struct StravaBike {
    /// Gear name in the export; refer to the bike by it when applying.
    #[schema(example = "2021 Cannondale Synapse")]
    pub key: String,
    pub brand: Option<String>,
    pub model: Option<String>,
    /// Strava's gear id, if the export has it.
    pub strava_gear_id: Option<String>,
    /// Rides with this bike in the export.
    pub rides: usize,
    /// Metres.
    pub distance: i64,
    pub first_ride_at: Option<Timestamp>,
    /// Long ago suggests a bike that is gone: create it retired, or skip it.
    pub last_ride_at: Option<Timestamp>,
    /// An existing bike that is likely the same: one mapped to this Strava
    /// gear before, or one with the same name.
    pub suggested_bike_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StravaSummary {
    /// Rides in the export.
    pub rides: usize,
    /// Of those, already in the app (imported before, or the same ride from
    /// another source). Applying skips them.
    pub already_imported: usize,
    /// Of those, overlapping other activities without being the same ride.
    /// Applying puts them in the "to resolve" list (`/v1/activity-conflicts`).
    pub conflicts: usize,
    /// Rides without a bike in Strava.
    pub without_gear: usize,
    /// Activities of other sports, not imported.
    pub not_rides: i32,
    /// Rows that could not be read.
    pub unreadable: i32,
    /// Rides with impossible values (a distance of 200 000 km, a start in
    /// the year 9999), not counted in `rides` and not imported.
    pub implausible: i32,
    pub bikes: Vec<StravaBike>,
}

/// How far reading the export has come.
#[derive(Debug, Serialize, ToSchema)]
pub struct ImportProgress {
    /// Original activity files read so far.
    pub files_done: i32,
    /// Original activity files to read; 0 until the list is known.
    pub files_total: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StravaImport {
    pub id: Uuid,
    pub status: ImportStatus,
    /// When `failed`: `not_a_zip`, `no_activities_csv`, `unknown_csv_layout`,
    /// `export_too_large` (more than 50,000 rides, 1,000 bikes or 20 GiB
    /// unpacked), `upload_lost` (the server restarted before reading it;
    /// upload again)
    /// or `internal` (reading it crashed the server twice or took over 30
    /// minutes).
    pub error: Option<String>,
    /// Present while `processing`.
    pub progress: Option<ImportProgress>,
    pub created_at: Timestamp,
    /// Unapplied imports are dropped after this.
    pub expires_at: Timestamp,
    /// Present when `ready`.
    pub summary: Option<StravaSummary>,
}

/// A stored activity, as [`classify`] compares it with the export.
#[derive(sqlx::FromRow)]
struct Existing {
    #[sqlx(flatten)]
    span: RideSpan,
    source: Source,
    external_id: Option<String>,
}

/// How many rides of the export are already in the app (`.0`) and how many
/// overlap other activities without being the same ride (`.1`), by the rule
/// of `activities::store::find_clash`. Computed in memory: an export has
/// thousands of rides, so one query per ride is too slow for a preview.
async fn classify(
    db: &mut PgConnection,
    user_id: Uuid,
    rides: &[ExportRide],
) -> Result<(usize, usize), ApiError> {
    let existing: Vec<Existing> = sqlx::query_as(
        "SELECT started_at, ended_at, distance, source, external_id FROM activity
             WHERE user_id = $1 ORDER BY started_at",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let strava_ids: HashSet<&str> = existing
        .iter()
        .filter(|e| e.source == Source::Strava)
        .filter_map(|e| e.external_id.as_deref())
        .collect();
    let (mut duplicates, mut conflicts) = (0, 0);
    for ride in rides {
        if strava_ids.contains(ride.external_id.as_str()) {
            duplicates += 1;
            continue;
        }
        let start = ride.started_at;
        let end = start.saturating_add(Duration::seconds(saturating_i64(
            ride.elapsed_time.max(ride.moving_time).round(),
        )));
        let span = RideSpan {
            started_at: start,
            ended_at: end,
            distance: saturating_i64(ride.distance.round()),
        };
        // Sorted by start: everything after `end` cannot overlap.
        let upto = existing.partition_point(|e| {
            e.span.started_at < end || (e.span.started_at == end && start == end)
        });
        let overlapping: Vec<_> = existing[..upto]
            .iter()
            .filter(|e| e.span.ended_at > start && e.span.started_at < e.span.ended_at)
            .collect();
        match overlapping.as_slice() {
            [] => {}
            [e] if e.span.same_ride(span) => {
                duplicates += 1;
            }
            _ => conflicts += 1,
        }
    }
    Ok((duplicates, conflicts))
}

/// The import as the user sees it, with a summary once it is read.
pub(super) async fn describe(
    db: &mut PgConnection,
    user_id: Uuid,
    row: ImportRow,
) -> Result<StravaImport, ApiError> {
    let status = row.status;
    let summary = match (status, row.bikes, row.rides) {
        (ImportStatus::Ready, Some(SqlJson(bikes)), Some(SqlJson(rides))) => {
            // Existing bikes by Strava gear id, else by lower-case name.
            let by_gear = mapping::by_gear(&mut *db, user_id, Source::Strava).await?;
            let by_name: Vec<(Uuid, String)> = sqlx::query_as(
                "SELECT id, lower(name) FROM component
                 WHERE user_id = $1 AND type = 'bike' ORDER BY id",
            )
            .bind(user_id)
            .fetch_all(&mut *db)
            .await?;
            let suggest = |b: &ExportBike| {
                let gear = b.gear_id.as_ref().and_then(|g| by_gear.get(g).copied());
                gear.or_else(|| {
                    let key = b.key.to_lowercase();
                    let (id, _) = by_name.iter().find(|(_, name)| *name == key)?;
                    Some(*id)
                })
            };
            let bikes = bikes
                .iter()
                .map(|b| {
                    let mine: Vec<_> = rides
                        .iter()
                        .filter(|r| r.gear.as_ref() == Some(&b.key))
                        .collect();
                    StravaBike {
                        key: b.key.clone(),
                        brand: b.brand.clone(),
                        model: b.model.clone(),
                        strava_gear_id: b.gear_id.clone(),
                        rides: mine.len(),
                        distance: mine
                            .iter()
                            .map(|r| saturating_i64(r.distance.round()))
                            .sum(),
                        first_ride_at: mine.iter().map(|r| r.started_at).min().map(Timestamp),
                        last_ride_at: mine.iter().map(|r| r.started_at).max().map(Timestamp),
                        suggested_bike_id: suggest(b),
                    }
                })
                .collect();
            let (already_imported, conflicts) = classify(db, user_id, &rides).await?;
            Some(StravaSummary {
                rides: rides.len(),
                already_imported,
                conflicts,
                without_gear: rides.iter().filter(|r| r.gear.is_none()).count(),
                not_rides: row.not_rides.unwrap_or(0),
                unreadable: row.unreadable.unwrap_or(0),
                implausible: row.implausible.unwrap_or(0),
                bikes,
            })
        }
        _ => None,
    };
    Ok(StravaImport {
        id: row.id,
        status,
        error: row.error,
        progress: (status == ImportStatus::Processing).then(|| ImportProgress {
            files_done: row.files_done.unwrap_or(0),
            files_total: row.files_total.unwrap_or(0),
        }),
        created_at: row.created_at.into(),
        expires_at: row.expires_at.into(),
        summary,
    })
}
