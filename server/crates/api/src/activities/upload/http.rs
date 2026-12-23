//! `/v1/activities/import`.

use std::time::Duration;

use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, State, multipart::MultipartRejection},
    http::{HeaderMap, StatusCode, header::CONTENT_LENGTH},
};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use super::store::{self, BikeChoice, ImportReport};
use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, Problem},
};

/// Largest upload in one request, all files together.
pub const MAX_UPLOAD_BYTES: usize = 100 * 1024 * 1024;
/// Most files in one upload.
const MAX_FILES: usize = 2000;
/// How long an upload waits for memory that others take.
const MEMORY_WAIT: Duration = Duration::from_secs(30);

/// Size of the request body as the client announced it; `None` if it did not.
/// The server reads no more than that.
pub(crate) fn announced_size(headers: &HeaderMap) -> Option<u64> {
    headers.get(CONTENT_LENGTH)?.to_str().ok()?.parse().ok()
}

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

/// Import activities from files.
///
/// Rides that are already there (same file, or a nearly identical activity)
/// are reported as duplicates and left alone, so uploading the same files
/// again is harmless. Rides that overlap other activities otherwise go to the
/// "to resolve" list (`/v1/activity-conflicts`). Files are parsed and
/// discarded; only the summaries are stored. A user's uploads are worked one
/// after the other.
#[utoipa::path(
    post,
    path = "/activities/import",
    tag = "activities",
    request_body(content = ImportFiles, content_type = "multipart/form-data"),
    responses(
        (status = 200, description = "What happened to each ride and file", body = ImportReport),
        (status = 400, description = "`malformed_body`: not a readable multipart body", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "`payload_too_large`: more than 100 MiB, 2000 files or 2 GiB unpacked in one upload", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "`unsupported_media_type`: not `multipart/form-data`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`no_files`, `unknown_bike` or `invalid_body` (bad `bike_id`/`unassigned`)", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "`uploads_busy`: too many uploads at the moment; try again later", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn import_files(
    State(state): State<AppState>,
    auth: CurrentUser,
    headers: HeaderMap,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<Json<ImportReport>, ApiError> {
    let mut multipart = multipart
        .map_err(|_| ApiError::new(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type"))?;

    // Before reading the files: they stay in memory until they are parsed.
    let slot = state.uploads.wait(auth.user_id).await?;
    let most = MAX_UPLOAD_BYTES as u64;
    let size = announced_size(&headers).map_or(most, |size| size.min(most));
    let memory = state
        .upload_memory
        .reserve(size, MEMORY_WAIT)
        .await
        .ok_or_else(|| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "uploads_busy"))?;
    let mut files = Vec::new();
    let mut bike_id = None;
    let mut unassigned = false;
    while let Some(field) = multipart.next_field().await.map_err(ApiError::multipart)? {
        match field.name() {
            Some("files") => {
                if files.len() >= MAX_FILES {
                    return Err(ApiError::payload_too_large());
                }
                let name = field.file_name().unwrap_or("").to_owned();
                let bytes = field.bytes().await.map_err(ApiError::multipart)?;
                files.push((name, bytes));
            }
            Some("bike_id") => {
                let text = field.text().await.map_err(ApiError::multipart)?;
                bike_id = Some(
                    text.trim()
                        .parse::<Uuid>()
                        .map_err(|_| ApiError::invalid("invalid_body"))?,
                );
            }
            Some("unassigned") => {
                let text = field.text().await.map_err(ApiError::multipart)?;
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
    let bike = match (unassigned, bike_id) {
        (true, Some(_)) => return Err(ApiError::invalid("invalid_body")),
        (true, None) => BikeChoice::None,
        (false, Some(id)) => BikeChoice::Bike(id),
        (false, None) => BikeChoice::Default,
    };

    // CPU-bound: off the async runtime, spread over all cores.
    let parsed = tokio::task::spawn_blocking(move || {
        // Kept until the files are gone, even if the client hangs up.
        let _held = (slot, memory);
        import::parse_many(files)
    })
    .await?
    .map_err(|_| ApiError::payload_too_large())?;

    let mut tx = state.db.begin().await?;
    let report = store::store_all(&mut tx, auth.user_id, bike, parsed).await?;
    tx.commit().await?;
    Ok(Json(report))
}
