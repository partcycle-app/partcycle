//! `POST /v1/activities/import`: upload FIT, GPX or TCX files (plain or
//! gzipped). Every file is parsed, its rides are stored as summaries and the
//! file is dropped. The bike choice applies to the whole upload.

use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, State, multipart::MultipartRejection},
    http::StatusCode,
};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::fields::saturating_i64;
use crate::{
    AppState,
    activities::{self, ActivityType, Clash, NewActivity, Point},
    auth::CurrentUser,
    conflicts,
    error::{ApiError, Problem},
    fields::MAX_NAME_LEN,
};
use import::ParsedFile;

/// Largest upload in one request, all files together.
pub const MAX_UPLOAD_BYTES: usize = 100 * 1024 * 1024;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(import_files))
        .layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES))
}

/// Multipart form of an upload.
#[derive(ToSchema)]
#[expect(
    dead_code,
    reason = "only describes the upload in the OpenAPI document"
)]
struct ImportFiles {
    /// One part per file: FIT, GPX or TCX, optionally gzipped (`.fit.gz`).
    /// The format is detected from the content.
    #[schema(value_type = Vec<String>, format = Binary)]
    files: Vec<Vec<u8>>,
    /// Bike for every ride in the upload. Without it (and without
    /// `unassigned`) the rides go to the default bike.
    bike_id: Option<Uuid>,
    /// `true` leaves the rides unassigned.
    unassigned: Option<bool>,
}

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
    pub fn new(results: Vec<FileResult>) -> Self {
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

fn multipart_error(err: axum::extract::multipart::MultipartError) -> ApiError {
    if err.status() == StatusCode::PAYLOAD_TOO_LARGE {
        ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large")
    } else {
        ApiError::new(StatusCode::BAD_REQUEST, "malformed_body")
    }
}

/// Import activities from files.
///
/// Rides that are already there (same file, or a nearly identical activity)
/// are reported as duplicates and left alone, so uploading the same files
/// again is harmless. Rides that overlap other activities otherwise go to the
/// "to resolve" list (`/v1/activity-conflicts`). Files are parsed and
/// discarded; only the summaries are stored.
#[utoipa::path(
    post,
    path = "/activities/import",
    tag = "activities",
    request_body(content = ImportFiles, content_type = "multipart/form-data"),
    responses(
        (status = 200, description = "What happened to each ride and file", body = ImportReport),
        (status = 400, description = "`malformed_body`: not a readable multipart body", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "`payload_too_large`: more than 100 MiB in one upload", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "`unsupported_media_type`: not `multipart/form-data`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`no_files`, `unknown_bike` or `invalid_body` (bad `bike_id`/`unassigned`)", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn import_files(
    State(state): State<AppState>,
    auth: CurrentUser,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<Json<ImportReport>, ApiError> {
    let mut multipart = multipart
        .map_err(|_| ApiError::new(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type"))?;

    let mut files = Vec::new();
    let mut bike_id = None;
    let mut unassigned = false;
    while let Some(field) = multipart.next_field().await.map_err(multipart_error)? {
        match field.name() {
            Some("files") => {
                let name = field.file_name().unwrap_or("").to_owned();
                let bytes = field.bytes().await.map_err(multipart_error)?;
                files.push((name, bytes));
            }
            Some("bike_id") => {
                let text = field.text().await.map_err(multipart_error)?;
                bike_id = Some(
                    text.trim()
                        .parse::<Uuid>()
                        .map_err(|_| ApiError::invalid("invalid_body"))?,
                );
            }
            Some("unassigned") => {
                let text = field.text().await.map_err(multipart_error)?;
                unassigned = match text.trim() {
                    "true" => true,
                    "false" => false,
                    _ => return Err(ApiError::invalid("invalid_body")),
                };
            }
            // Unknown parts are ignored, as unknown JSON fields are.
            _ => {}
        }
    }
    if files.is_empty() {
        return Err(ApiError::invalid("no_files"));
    }
    if unassigned && bike_id.is_some() {
        return Err(ApiError::invalid("invalid_body"));
    }

    // CPU-bound: off the async runtime, spread over all cores.
    let parsed = tokio::task::spawn_blocking(move || import::parse_many(files)).await?;

    let mut tx = state.db.begin().await?;
    let bike_id = match (unassigned, bike_id) {
        (true, _) => None,
        (false, Some(id)) => {
            activities::check_bike(&mut tx, auth.user_id, Some(id)).await?;
            Some(id)
        }
        (false, None) => activities::default_bike(&mut tx, auth.user_id).await?,
    };
    activities::lock_user(&mut tx, auth.user_id).await?;

    let mut results = Vec::new();
    for (file, parsed) in parsed {
        match parsed {
            Ok(parsed) => {
                store(&mut tx, auth.user_id, bike_id, &file, &parsed, &mut results).await?;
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
    tx.commit().await?;
    Ok(Json(ImportReport::new(results)))
}

/// Stores the rides of one parsed file, skipping duplicates and non-rides.
async fn store(
    db: &mut sqlx::PgConnection,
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
        let Some(r#type) = summary.r#type.map(ActivityType::from) else {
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
            source: parsed.format.into(),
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
                conflicts::forget(db, user_id, &new).await?;
                results.push(result(Outcome::Created, Some(id), None));
            }
        }
    }
    Ok(())
}
