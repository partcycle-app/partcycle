//! The endpoints under `/v1/strava-imports`.

use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, State, multipart::MultipartRejection},
    http::{HeaderMap, StatusCode},
};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use super::{
    apply::{self, ApplyStravaImport, StravaImportResult},
    parsed::ParsedExport,
    preview::{self, StravaImport},
    read::{self, ReadExport},
    storage,
    store::{self, StravaImportEntry},
};
use crate::{
    AppState,
    activities::upload::announced_size,
    auth::CurrentUser,
    error::{ApiError, IdPath, JsonBody, Problem},
    pagination::Page,
};

pub fn router() -> OpenApiRouter<AppState> {
    // Exports carry every original file, so they get big. The size limit
    // (`ImportConfig::max_export_bytes`) is checked while storing.
    let upload = OpenApiRouter::new()
        .routes(routes!(create_import))
        .layer(DefaultBodyLimit::disable());
    let parsed = OpenApiRouter::new()
        .routes(routes!(create_parsed_import))
        .layer(DefaultBodyLimit::max(MAX_PARSED_BYTES));
    OpenApiRouter::new()
        .routes(routes!(list_imports))
        .routes(routes!(get_limits))
        .routes(routes!(get_import, delete_import))
        .routes(routes!(apply_import))
        .merge(upload)
        .merge(parsed)
}

/// Largest export already read by the client: the most rides we take, with
/// room for long names.
const MAX_PARSED_BYTES: usize = 32 * 1024 * 1024;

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
        (status = 503, description = "`import_storage_full`: no room for the export at the moment; try again later", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_import(
    State(state): State<AppState>,
    auth: CurrentUser,
    headers: HeaderMap,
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

    // Exports are far too big for memory, so they are stored as they come in.
    // An upload that ends early leaves nothing behind.
    let id = Uuid::now_v7();
    let most = state.imports.max_export_bytes;
    let reserved = announced_size(&headers).map_or(most, |size| size.min(most));
    let mut stored = None;
    while let Some(mut field) = multipart.next_field().await.map_err(ApiError::multipart)? {
        if field.name() != Some("file") || stored.is_some() {
            continue;
        }
        let mut upload = storage::Upload::begin(&state.imports, id, reserved).await?;
        let mut size = 0u64;
        while let Some(chunk) = field.chunk().await.map_err(ApiError::multipart)? {
            size += chunk.len() as u64;
            if size > most {
                return Err(ApiError::payload_too_large());
            }
            upload = upload.write(chunk).await?;
        }
        stored = Some((upload, size));
    }
    let (upload, size) = stored.ok_or(ApiError::invalid("no_files"))?;
    // The job may start right after the commit, so the file comes first.
    upload.finish(size).await?;
    if let Err(err) = enqueue(&state, auth.user_id, id).await {
        storage::remove(&state.imports, id).await;
        return Err(err);
    }

    let mut db = state.db.acquire().await?;
    let row = store::load(&mut db, auth.user_id, id).await?;
    let import = preview::describe(&mut db, auth.user_id, row).await?;
    Ok((StatusCode::ACCEPTED, Json(import)))
}

/// Import a Strava bulk export the client has read itself.
///
/// For clients that can read the ZIP on the user's device, so that only the
/// rides go over the wire. The import is `ready` right away; go on as with an
/// uploaded export.
#[utoipa::path(
    post,
    path = "/strava-imports/parsed",
    tag = "strava-imports",
    request_body = ParsedExport,
    responses(
        (status = 201, description = "Ready to be applied", body = StravaImport),
        (status = 400, description = "`malformed_body`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`import_running`: another export of this user is still being read", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "`payload_too_large`: more than 32 MiB", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "`unsupported_media_type`: not JSON", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`export_too_large` (more than 50,000 rides or 1,000 bikes), `duplicate_bike_key`, `unknown_bike_key` (a ride's `gear` is not in `bikes`) or `invalid_body`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_parsed_import(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(parsed): JsonBody<ParsedExport>,
) -> Result<(StatusCode, Json<StravaImport>), ApiError> {
    let (export, implausible) = read::plausible(parsed.checked()?);
    let id = Uuid::now_v7();
    let mut tx = state.db.begin().await?;
    store::create(&mut tx, auth.user_id, id).await?;
    store::finish(&mut tx, id, &export, implausible).await?;
    let row = store::load(&mut tx, auth.user_id, id).await?;
    let import = preview::describe(&mut tx, auth.user_id, row).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(import)))
}

/// Adds the import together with the job that reads it.
async fn enqueue(state: &AppState, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let mut tx = state.db.begin().await?;
    store::create(&mut tx, user_id, id).await?;
    state
        .jobs
        .insert(ReadExport { import_id: id })
        .tx(&mut tx)
        .await
        .map_err(|err| ApiError::Internal(anyhow::anyhow!(err)))?;
    tx.commit().await?;
    Ok(())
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

/// What an export may be at most on this server.
#[derive(Debug, Serialize, ToSchema)]
struct StravaImportLimits {
    /// Largest export ZIP accepted, in bytes.
    #[schema(example = 1_073_741_824)]
    max_bytes: u64,
}

/// Get the limits of an upload, to tell the user before it starts.
#[utoipa::path(
    get,
    path = "/strava-imports/limits",
    tag = "strava-imports",
    responses((status = 200, description = "The limits", body = StravaImportLimits)),
)]
async fn get_limits(State(state): State<AppState>, _auth: CurrentUser) -> Json<StravaImportLimits> {
    Json(StravaImportLimits {
        max_bytes: state.imports.max_export_bytes,
    })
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
