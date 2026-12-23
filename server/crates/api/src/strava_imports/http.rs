//! The endpoints under `/v1/strava-imports`.

use std::io::Write;

use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, State, multipart::MultipartRejection},
    http::StatusCode,
};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    apply::{self, ApplyStravaImport, StravaImportResult},
    preview::{self, StravaImport},
    read::ReadExport,
    spool,
    store::{self, StravaImportEntry},
};
use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, IdPath, JsonBody, Problem},
    pagination::Page,
};

pub fn router() -> OpenApiRouter<AppState> {
    // Exports carry every original file, so they get big. The size limit
    // (`ImportConfig::max_export_bytes`) is checked while spooling.
    let upload = OpenApiRouter::new()
        .routes(routes!(create_import))
        .layer(DefaultBodyLimit::disable());
    OpenApiRouter::new()
        .routes(routes!(list_imports))
        .routes(routes!(get_import, delete_import))
        .routes(routes!(apply_import))
        .merge(upload)
}

/// After how many uploaded bytes to look again whether the spool folder has
/// room.
const CHECK_ROOM_EVERY: u64 = 16 * 1024 * 1024;

/// Multipart form of an export upload.
#[derive(ToSchema)]
#[expect(
    dead_code,
    reason = "only describes the upload in the OpenAPI document"
)]
struct UploadExport {
    /// The ZIP from Strava's "Download your account data", as is.
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
}

/// Upload a Strava bulk export.
///
/// Answers `202` right away; the export is read in the background. Poll
/// `GET /v1/strava-imports/{id}` until `status` is `ready`, then apply it.
#[utoipa::path(
    post,
    path = "/strava-imports",
    tag = "strava-imports",
    request_body(content = UploadExport, content_type = "multipart/form-data"),
    responses(
        (status = 202, description = "Accepted, being read", body = StravaImport),
        (status = 400, description = "`malformed_body`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`import_running`: another export of this user is still being uploaded or read", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "`payload_too_large`: more than the server's limit (1 GiB by default)", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "`unsupported_media_type`: not `multipart/form-data`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`no_files`: no `file` part", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "`import_storage_full`: too many exports are waiting to be read; try again later", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_import(
    State(state): State<AppState>,
    auth: CurrentUser,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<(StatusCode, Json<StravaImport>), ApiError> {
    let mut multipart = multipart
        .map_err(|_| ApiError::new(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type"))?;

    // Refuse early, before a gigabyte goes over the wire. The slot covers the
    // time until the import is stored; from then on the unique index does.
    let _slot = state
        .exports
        .try_take(auth.user_id)
        .ok_or_else(store::import_running)?;
    if store::is_running(&state.db, auth.user_id).await? {
        return Err(store::import_running());
    }

    // Spool to a temporary file in the spool folder: exports are far too
    // big for memory. It is deleted on drop unless handed to the job.
    let mut spooled = None;
    while let Some(mut field) = multipart.next_field().await.map_err(ApiError::multipart)? {
        if field.name() != Some("file") || spooled.is_some() {
            continue;
        }
        let mut file = tempfile::NamedTempFile::new_in(&state.imports.spool_dir)?;
        let mut size = 0u64;
        let mut checked = None;
        while let Some(chunk) = field.chunk().await.map_err(ApiError::multipart)? {
            size += chunk.len() as u64;
            if size > state.imports.max_export_bytes {
                return Err(ApiError::payload_too_large());
            }
            // Now and then, as it reads the folder.
            let check = checked.is_none_or(|at| size - at >= CHECK_ROOM_EVERY);
            if check {
                checked = Some(size);
            }
            let imports = state.imports.clone();
            file = tokio::task::spawn_blocking(move || {
                if check && !spool::has_room(&imports.spool_dir, imports.max_spool_bytes) {
                    return Err(ApiError::new(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "import_storage_full",
                    ));
                }
                file.write_all(&chunk)?;
                Ok(file)
            })
            .await??;
        }
        spooled = Some(file);
    }
    let file = spooled.ok_or(ApiError::invalid("no_files"))?;

    let mut tx = state.db.begin().await?;
    let id = store::create(&mut tx, auth.user_id).await?;
    state
        .jobs
        .insert(ReadExport { import_id: id })
        .tx(&mut tx)
        .await
        .map_err(|err| ApiError::Internal(anyhow::anyhow!(err)))?;
    let path = spool::spool_path(&state.imports.spool_dir, id);
    file.persist(&path).map_err(|err| err.error)?;
    if let Err(err) = tx.commit().await {
        // The job never sees the file; a leftover is only disk space.
        if let Err(remove) = std::fs::remove_file(&path) {
            tracing::warn!(error = %remove, path = %path.display(), "spooled export not removed");
        }
        return Err(err.into());
    }

    let mut db = state.db.acquire().await?;
    let row = store::load(&mut db, auth.user_id, id).await?;
    let import = preview::describe(&mut db, auth.user_id, row).await?;
    Ok((StatusCode::ACCEPTED, Json(import)))
}

/// List the imports that wait to be read or applied, newest first.
///
/// Applied, discarded and expired imports are gone. Always one page.
#[utoipa::path(
    get,
    path = "/strava-imports",
    tag = "strava-imports",
    responses((status = 200, description = "The imports", body = Page<StravaImportEntry>)),
)]
async fn list_imports(
    State(state): State<AppState>,
    auth: CurrentUser,
) -> Result<Json<Page<StravaImportEntry>>, ApiError> {
    Ok(Json(Page::single(
        store::list(&state.db, auth.user_id).await?,
    )))
}

/// Get an import with the bikes found in the export.
#[utoipa::path(
    get,
    path = "/strava-imports/{id}",
    tag = "strava-imports",
    params(("id" = Uuid, Path, description = "Import id")),
    responses(
        (status = 200, description = "The import", body = StravaImport),
        (status = 404, description = "`not_found`, also once applied or expired", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_import(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<StravaImport>, ApiError> {
    let mut db = state.db.acquire().await?;
    let row = store::load(&mut db, auth.user_id, id).await?;
    Ok(Json(preview::describe(&mut db, auth.user_id, row).await?))
}

/// Discard an import without applying it.
#[utoipa::path(
    delete,
    path = "/strava-imports/{id}",
    tag = "strava-imports",
    params(("id" = Uuid, Path, description = "Import id")),
    responses(
        (status = 204, description = "Discarded"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_import(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    if !store::discard(&state.db, auth.user_id, id).await? {
        return Err(ApiError::not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Apply an import: create or map the bikes and store the rides.
///
/// The import is used up afterwards (`404`). If the user had no default
/// bike, the created, not retired bike with the most recent ride becomes the
/// default, so later uploads have a home.
#[utoipa::path(
    post,
    path = "/strava-imports/{id}/apply",
    tag = "strava-imports",
    params(("id" = Uuid, Path, description = "Import id")),
    request_body = ApplyStravaImport,
    responses(
        (status = 200, description = "Applied", body = StravaImportResult),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`import_not_ready`: still processing or failed", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`missing_bike_mapping`, `unknown_bike_key`, `duplicate_bike_key`, `unknown_bike`, or `invalid_body` (e.g. `assign` without `bike_id`)", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn apply_import(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<ApplyStravaImport>,
) -> Result<Json<StravaImportResult>, ApiError> {
    let mut tx = state.db.begin().await?;
    let result = apply::apply(&mut tx, auth.user_id, id, &req).await?;
    tx.commit().await?;
    Ok(Json(result))
}
