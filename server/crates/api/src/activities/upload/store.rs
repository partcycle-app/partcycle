//! Storing the rides of uploaded files.

use std::slice;

use import::ParsedFile;
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    activities::{
        conflicts::store as conflicts,
        store::{self as activities, Clash, NewActivity, Point},
    },
    bikes::store as bikes,
    error::ApiError,
    fields::{MAX_NAME_LEN, saturating_i64},
};

/// What happened to one ride (or one file that could not be read).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Stored as a new activity.
    Created,
    /// The same ride is already there (same file, or a nearly identical
    /// activity from another source); nothing was changed.
    Duplicate,
    /// Overlaps other activities without being the same ride. Not stored
    /// yet: it waits under `/v1/activity-conflicts/{conflict_id}`.
    Conflict,
    /// Not a ride (e.g. a run); not imported.
    Skipped,
    /// The file could not be read; see `code`.
    Failed,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FileResult {
    /// File name as uploaded.
    #[schema(example = "2027-03-01-morning.fit")]
    pub file: String,
    pub outcome: Outcome,
    /// The new activity (`created`) or the one it duplicates (`duplicate`).
    pub activity_id: Option<Uuid>,
    /// The entry in the "to resolve" list (`conflict`).
    pub conflict_id: Option<Uuid>,
    /// Why it failed or was skipped.
    pub code: Option<FileCode>,
}

/// Why a file or ride was not imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FileCode {
    /// Not a FIT, GPX or TCX file.
    UnsupportedFile,
    /// Broken or not what it claims to be.
    InvalidFile,
    /// The track has no times, so the ride cannot be placed.
    NoTimestamps,
    /// More than 64 MiB unpacked, or more than 100 rides.
    FileTooLarge,
    /// Implausible values, e.g. a negative distance.
    InvalidValues,
    /// A run, hike or other sport (`skipped`).
    NotARide,
}

impl From<import::FileError> for FileCode {
    fn from(err: import::FileError) -> Self {
        match err {
            import::FileError::Unsupported => Self::UnsupportedFile,
            import::FileError::Invalid => Self::InvalidFile,
            import::FileError::NoTimestamps => Self::NoTimestamps,
            import::FileError::TooLarge => Self::FileTooLarge,
        }
    }
}

/// Counts per outcome and one entry per ride or unreadable file.
#[derive(Debug, Serialize, ToSchema)]
pub struct ImportReport {
    pub created: usize,
    pub duplicates: usize,
    pub conflicts: usize,
    pub skipped: usize,
    pub failed: usize,
    pub results: Vec<FileResult>,
}

impl ImportReport {
    fn new(results: Vec<FileResult>) -> Self {
        let count = |o| results.iter().filter(|r| r.outcome == o).count();
        Self {
            created: count(Outcome::Created),
            duplicates: count(Outcome::Duplicate),
            conflicts: count(Outcome::Conflict),
            skipped: count(Outcome::Skipped),
            failed: count(Outcome::Failed),
            results,
        }
    }
}

/// The bike the rides of an upload go to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BikeChoice {
    /// The user's default bike, if there is one.
    Default,
    Bike(Uuid),
    /// No bike.
    None,
}

/// Stores the rides of the parsed files (by name) and says what happened to
/// each.
pub async fn store_all(
    db: &mut PgConnection,
    user_id: Uuid,
    bike: BikeChoice,
    parsed: Vec<(String, Result<ParsedFile, import::FileError>)>,
) -> Result<ImportReport, ApiError> {
    let bike_id = match bike {
        BikeChoice::None => None,
        BikeChoice::Bike(id) => {
            bikes::check_bike(&mut *db, user_id, Some(id)).await?;
            Some(id)
        }
        BikeChoice::Default => bikes::default_bike(&mut *db, user_id).await?,
    };
    activities::lock_user(&mut *db, user_id).await?;

    let mut results = Vec::new();
    for (file, parsed) in parsed {
        match parsed {
            Ok(parsed) => {
                store(&mut *db, user_id, bike_id, &file, &parsed, &mut results).await?;
            }
            Err(err) => results.push(FileResult {
                file,
                outcome: Outcome::Failed,
                activity_id: None,
                conflict_id: None,
                code: Some(err.into()),
            }),
        }
    }
    Ok(ImportReport::new(results))
}

/// Stores the rides of one parsed file, skipping duplicates and non-rides.
async fn store(
    db: &mut PgConnection,
    user_id: Uuid,
    bike_id: Option<Uuid>,
    file: &str,
    parsed: &ParsedFile,
    results: &mut Vec<FileResult>,
) -> Result<(), ApiError> {
    for (n, summary) in parsed.activities.iter().enumerate() {
        let result = |outcome, activity_id, code| FileResult {
            file: file.to_owned(),
            outcome,
            activity_id,
            conflict_id: None,
            code,
        };
        let Some(r#type) = summary.r#type.map(activities::file_type) else {
            results.push(result(Outcome::Skipped, None, Some(FileCode::NotARide)));
            continue;
        };
        let external_id = parsed.external_id(n);
        let new = NewActivity {
            bike_id,
            r#type,
            name: summary
                .name
                .as_deref()
                .map(|n| n.trim().chars().take(MAX_NAME_LEN).collect()),
            started_at: summary.started_at,
            distance: saturating_i64(summary.distance.round()),
            moving_time: saturating_i64(summary.moving_time.round()),
            elapsed_time: saturating_i64(summary.elapsed_time.max(summary.moving_time).round()),
            elevation_gain: summary.elevation_gain.map(|e| saturating_i64(e.round())),
            elevation_loss: summary.elevation_loss.map(|e| saturating_i64(e.round())),
            start: summary.start.map(Point::from),
            source: activities::file_source(parsed.format),
            external_id: Some(external_id.clone()),
            source_gear_id: None,
            origin: None,
            device_name: None,
        }
        .validated();
        let Ok(new) = new else {
            results.push(result(Outcome::Failed, None, Some(FileCode::InvalidValues)));
            continue;
        };
        match activities::find_clash(db, user_id, &new, None).await? {
            Clash::Duplicate(existing) => {
                results.push(result(Outcome::Duplicate, Some(existing), None));
            }
            Clash::Overlap(_) => {
                let (conflict, _) = conflicts::park(db, user_id, &new).await?;
                results.push(FileResult {
                    conflict_id: Some(conflict),
                    ..result(Outcome::Conflict, None, None)
                });
            }
            Clash::None => {
                let id = new.insert(db, user_id).await?;
                conflicts::forget(db, user_id, slice::from_ref(&new)).await?;
                results.push(result(Outcome::Created, Some(id), None));
            }
        }
    }
    Ok(())
}
