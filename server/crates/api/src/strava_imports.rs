//! Importing a Strava bulk export in two steps.
//!
//! 1. `POST /v1/strava-imports` uploads the export ZIP. It is spooled to the
//!    spool folder and read by a background job ([`ReadExportWorker`]),
//!    which deletes it afterwards; the parsed ride summaries wait in
//!    `strava_import` for at most a day. One import per user runs at a time.
//! 2. `GET /v1/strava-imports/{id}` shows the bikes found in the export with
//!    their rides and a suggested app bike, and
//!    `POST /v1/strava-imports/{id}/apply` stores the rides with the user's
//!    mapping: each Strava bike goes to an existing bike, a new bike or no
//!    bike. Rides already in the app are skipped, so a second export later
//!    only adds what is new.

use std::{
    collections::{HashMap, HashSet},
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering},
};

use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, State, multipart::MultipartRejection},
    http::StatusCode,
};
use riverqueue::{
    BoxError, Job, JobArgs, WorkCancelled, WorkContext, WorkOutcome, Worker, WorkerTimeout,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool, Postgres, Transaction, types::Json as SqlJson};
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::fields::saturating_i64;
use crate::{
    AppState,
    activities::{self, Clash, NewActivity, Source},
    auth::CurrentUser,
    bike_mapping::{BikeMapping, MappingAction},
    components::{ComponentType, Fields, NewFields},
    config::ImportConfig,
    conflicts,
    error::{ApiError, IdPath, JsonBody, Problem},
    fields::{MAX_NAME_LEN, Timestamp},
    notifications::{
        Notification, Notifier,
        import_finished::{ImportFinished, ImportOutcome, ImportSource},
    },
};
use import::strava::{self, ExportBike, ExportRide};

pub fn router() -> OpenApiRouter<AppState> {
    // Exports carry every original file, so they get big. The size limit
    // (`ImportConfig::max_export_bytes`) is checked while spooling.
    let upload = OpenApiRouter::new()
        .routes(routes!(create_import))
        .layer(DefaultBodyLimit::disable());
    OpenApiRouter::new()
        .routes(routes!(get_import, delete_import))
        .routes(routes!(apply_import))
        .merge(upload)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportStatus {
    /// The export is being read; ask again in a moment.
    Processing,
    /// Read; `summary` is there and the import can be applied.
    Ready,
    /// Could not be read; see `error`.
    Failed,
}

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
    /// `upload_lost` (the server restarted before reading it; upload again)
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

#[derive(sqlx::FromRow)]
struct ImportRow {
    id: Uuid,
    status: String,
    error: Option<String>,
    bikes: Option<SqlJson<Vec<ExportBike>>>,
    rides: Option<SqlJson<Vec<ExportRide>>>,
    not_rides: Option<i32>,
    unreadable: Option<i32>,
    files_total: Option<i32>,
    files_done: Option<i32>,
    created_at: OffsetDateTime,
    expires_at: OffsetDateTime,
}

impl ImportRow {
    fn status(&self) -> ImportStatus {
        match self.status.as_str() {
            "ready" => ImportStatus::Ready,
            "failed" => ImportStatus::Failed,
            _ => ImportStatus::Processing,
        }
    }
}

const IMPORT_COLUMNS: &str = "id, status, error, bikes, rides, not_rides, unreadable, \
     files_total, files_done, created_at, expires_at";

async fn load_row(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    lock: bool,
) -> Result<ImportRow, ApiError> {
    let lock = if lock { "FOR UPDATE" } else { "" };
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {IMPORT_COLUMNS} FROM strava_import
         WHERE id = $1 AND user_id = $2 AND expires_at > now() {lock}"
    )))
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(ApiError::not_found)
}

/// How many rides of the export are already in the app (`.0`) and how many
/// overlap other activities without being the same ride (`.1`), by the rule
/// of [`activities::find_clash`]. Computed in memory: an export has
/// thousands of rides, so one query per ride is too slow for a preview.
async fn classify(
    db: &mut PgConnection,
    user_id: Uuid,
    rides: &[ExportRide],
) -> Result<(usize, usize), ApiError> {
    let existing: Vec<(OffsetDateTime, OffsetDateTime, i64, String, Option<String>)> =
        sqlx::query_as(
            "SELECT started_at, ended_at, distance, source, external_id FROM activity
             WHERE user_id = $1 ORDER BY started_at",
        )
        .bind(user_id)
        .fetch_all(db)
        .await?;
    let strava_ids: HashSet<&str> = existing
        .iter()
        .filter(|e| e.3 == "strava")
        .filter_map(|e| e.4.as_deref())
        .collect();
    let (mut duplicates, mut conflicts) = (0, 0);
    for ride in rides {
        if strava_ids.contains(ride.external_id.as_str()) {
            duplicates += 1;
            continue;
        }
        let start = ride.started_at;
        let end = start
            + Duration::seconds(saturating_i64(
                ride.elapsed_time.max(ride.moving_time).round(),
            ));
        let distance = saturating_i64(ride.distance.round());
        // Sorted by start: everything after `end` cannot overlap.
        let upto = existing.partition_point(|e| e.0 < end || (e.0 == end && start == end));
        let overlapping: Vec<_> = existing[..upto]
            .iter()
            .filter(|e| e.1 > start && e.0 < e.1)
            .collect();
        match overlapping.as_slice() {
            [] => {}
            [e] if activities::same_ride((e.0, e.1, e.2), (start, end, distance)) => {
                duplicates += 1;
            }
            _ => conflicts += 1,
        }
    }
    Ok((duplicates, conflicts))
}

async fn to_response(
    db: &mut PgConnection,
    user_id: Uuid,
    row: ImportRow,
) -> Result<StravaImport, ApiError> {
    let status = row.status();
    let summary = match (status, row.bikes, row.rides) {
        (ImportStatus::Ready, Some(SqlJson(bikes)), Some(SqlJson(rides))) => {
            // Existing bikes by Strava gear id and by lower-case name.
            let known: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
                "SELECT c.id, lower(c.name), bp.strava_gear_id
                 FROM component c LEFT JOIN bike_profile bp ON bp.component_id = c.id
                 WHERE c.user_id = $1 AND c.type = 'bike' ORDER BY c.id",
            )
            .bind(user_id)
            .fetch_all(&mut *db)
            .await?;
            let suggest = |b: &ExportBike| {
                let by_gear = b.gear_id.as_ref().and_then(|g| {
                    known
                        .iter()
                        .find(|(_, _, k)| k.as_ref() == Some(g))
                        .map(|(id, _, _)| *id)
                });
                by_gear.or_else(|| {
                    let name = b.key.to_lowercase();
                    known
                        .iter()
                        .find(|(_, n, _)| *n == name)
                        .map(|(id, _, _)| *id)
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

fn multipart_error(err: axum::extract::multipart::MultipartError) -> ApiError {
    if err.status() == StatusCode::PAYLOAD_TOO_LARGE {
        ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large")
    } else {
        ApiError::new(StatusCode::BAD_REQUEST, "malformed_body")
    }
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
        (status = 409, description = "`import_running`: another export of this user is still being read", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "`payload_too_large`: more than the server's limit (4 GiB by default)", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "`unsupported_media_type`: not `multipart/form-data`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`no_files`: no `file` part", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_import(
    State(state): State<AppState>,
    auth: CurrentUser,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<(StatusCode, Json<StravaImport>), ApiError> {
    let mut multipart = multipart
        .map_err(|_| ApiError::new(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type"))?;

    // Refuse early, before gigabytes go over the wire; the unique index
    // below settles races.
    let running: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM strava_import
         WHERE user_id = $1 AND status = 'processing' AND expires_at > now())",
    )
    .bind(auth.user_id)
    .fetch_one(&state.db)
    .await?;
    if running {
        return Err(import_running());
    }

    // Spool to a temporary file in the spool folder: exports are far too
    // big for memory. It is deleted on drop unless handed to the job.
    let mut spooled = None;
    while let Some(mut field) = multipart.next_field().await.map_err(multipart_error)? {
        if field.name() != Some("file") || spooled.is_some() {
            continue;
        }
        let mut file = tempfile::NamedTempFile::new_in(&state.imports.spool_dir)?;
        let mut size = 0u64;
        while let Some(chunk) = field.chunk().await.map_err(multipart_error)? {
            size += chunk.len() as u64;
            if size > state.imports.max_export_bytes {
                return Err(ApiError::new(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "payload_too_large",
                ));
            }
            file = tokio::task::spawn_blocking(move || file.write_all(&chunk).map(|()| file))
                .await??;
        }
        spooled = Some(file);
    }
    let file = spooled.ok_or(ApiError::invalid("no_files"))?;

    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM strava_import WHERE expires_at <= now()")
        .execute(&mut *tx)
        .await?;
    let id: Uuid =
        sqlx::query_scalar("INSERT INTO strava_import (user_id) VALUES ($1) RETURNING id")
            .bind(auth.user_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|err| match &err {
                sqlx::Error::Database(e) if e.is_unique_violation() => import_running(),
                _ => err.into(),
            })?;
    state
        .jobs
        .insert(ReadExport { import_id: id })
        .tx(&mut tx)
        .await
        .map_err(|err| ApiError::Internal(anyhow::anyhow!(err)))?;
    let path = spool_path(&state.imports.spool_dir, id);
    file.persist(&path).map_err(|err| err.error)?;
    if let Err(err) = tx.commit().await {
        // The job never sees the file; a leftover is only disk space.
        if let Err(remove) = std::fs::remove_file(&path) {
            tracing::warn!(error = %remove, path = %path.display(), "spooled export not removed");
        }
        return Err(err.into());
    }

    let mut db = state.db.acquire().await?;
    let row = load_row(&mut db, auth.user_id, id, false).await?;
    let import = to_response(&mut db, auth.user_id, row).await?;
    Ok((StatusCode::ACCEPTED, Json(import)))
}

fn import_running() -> ApiError {
    ApiError::new(StatusCode::CONFLICT, "import_running")
}

fn spool_path(dir: &Path, id: Uuid) -> PathBuf {
    dir.join(format!("strava-{id}.zip"))
}

/// Job: read the spooled export of a Strava import.
#[derive(Debug, Clone, Serialize, Deserialize, JobArgs)]
#[river(kind = "read_strava_export", queue = "imports", max_attempts = 3)]
pub struct ReadExport {
    pub import_id: Uuid,
}

/// Works [`ReadExport`] jobs: parses the export on all cores, writes the
/// progress to the import row about once a second, stores the result and
/// deletes the spooled file.
pub struct ReadExportWorker {
    pub db: PgPool,
    pub config: Arc<ImportConfig>,
}

/// How long reading one export may take. Generous: a big export on a small
/// machine takes minutes.
const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_mins(30);

impl Worker<ReadExport> for ReadExportWorker {
    type Error = BoxError;

    fn timeout(&self, _job: &Job<ReadExport>) -> WorkerTimeout {
        WorkerTimeout::After(READ_TIMEOUT)
    }

    async fn work(
        &self,
        context: WorkContext,
        job: Job<ReadExport>,
    ) -> Result<WorkOutcome, BoxError> {
        let id = job.args.import_id;
        let jobs = context.client().ok_or("job context without client")?;
        let last = job.row.attempt >= job.row.max_attempts;
        // Attempts that died with the process (rescued by River). If such
        // an attempt was the last one, River discards the job without us
        // and the import would stay `processing` until it expires.
        let crashes: i32 = job
            .row
            .metadata
            .get(riverqueue::METADATA_KEY_RESCUE_COUNT)
            .ok()
            .flatten()
            .unwrap_or(0);
        if last && crashes > 0 {
            // Likely the export itself (memory), so do not try a last time.
            tracing::error!(%id, crashes, "Strava export crashed the reader before; giving up");
            fail(&self.db, jobs, id, "internal").await?;
            remove_spooled(&spool_path(&self.config.spool_dir, id));
            return Ok(WorkOutcome::Complete);
        }
        let result = self.read(id, jobs, &context).await;
        let cancelled = result
            .as_ref()
            .is_err_and(|err| WorkCancelled::is_in_chain(err.as_ref()));
        if result.is_err() && last && !cancelled {
            // River discards the job now: settle the import first.
            fail(&self.db, jobs, id, "internal").await?;
            remove_spooled(&spool_path(&self.config.spool_dir, id));
        }
        result
    }
}

impl ReadExportWorker {
    async fn read(
        &self,
        id: Uuid,
        jobs: &riverqueue::Client,
        context: &WorkContext,
    ) -> Result<WorkOutcome, BoxError> {
        let started = tokio::time::Instant::now();
        let path = spool_path(&self.config.spool_dir, id);
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM strava_import WHERE id = $1 AND status = 'processing')",
        )
        .bind(id)
        .fetch_one(&self.db)
        .await?;
        if !exists {
            // Discarded (or expired) meanwhile.
            remove_spooled(&path);
            return Ok(WorkOutcome::Complete);
        }
        if !path.exists() {
            fail(&self.db, jobs, id, "upload_lost").await?;
            return Ok(WorkOutcome::Complete);
        }

        let progress = Arc::new(strava::Progress::default());
        let mut read = tokio::task::spawn_blocking({
            let (path, progress) = (path.clone(), progress.clone());
            move || strava::read_zip(&path, &progress)
        });
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(1));
        let read = loop {
            tokio::select! {
                result = &mut read => break result,
                () = context.cancellation_token().cancelled() => {
                    if started.elapsed() + std::time::Duration::from_secs(1) >= READ_TIMEOUT {
                        // Too big for this machine: another try ends the same.
                        tracing::error!(%id, "reading a Strava export timed out");
                        fail(&self.db, jobs, id, "internal").await?;
                        remove_spooled(&path);
                        return Ok(WorkOutcome::Complete);
                    }
                    // The app is stopping: River hands the job out again
                    // without counting this attempt. The parse thread ends
                    // with the process.
                    return Err(WorkCancelled.into());
                }
                _ = tick.tick() => {
                    sqlx::query(
                        "UPDATE strava_import SET files_total = $2, files_done = $3 WHERE id = $1",
                    )
                    .bind(id)
                    .bind(count(progress.total.load(Ordering::Relaxed)))
                    .bind(count(progress.done.load(Ordering::Relaxed)))
                    .execute(&self.db)
                    .await?;
                }
            }
        };
        match read {
            Ok(Ok(export)) => {
                let mut tx = self.db.begin().await?;
                let user_id: Option<Uuid> = sqlx::query_scalar(
                    "UPDATE strava_import
                     SET status = 'ready', bikes = $2, rides = $3, not_rides = $4,
                         unreadable = $5
                     WHERE id = $1 AND status = 'processing'
                     RETURNING user_id",
                )
                .bind(id)
                .bind(SqlJson(&export.bikes))
                .bind(SqlJson(&export.rides))
                .bind(count(export.not_rides))
                .bind(count(export.unreadable))
                .fetch_optional(&mut *tx)
                .await?;
                if let Some(user_id) = user_id {
                    let outcome = ImportOutcome::Ready {
                        bikes: i64::try_from(export.bikes.len()).unwrap_or(i64::MAX),
                        rides: i64::try_from(export.rides.len()).unwrap_or(i64::MAX),
                    };
                    notify(&mut tx, jobs, user_id, id, outcome).await?;
                }
                tx.commit().await?;
            }
            Ok(Err(err)) => fail(&self.db, jobs, id, err.code()).await?,
            Err(err) => {
                tracing::error!(error = ?err, %id, "reading a Strava export panicked");
                fail(&self.db, jobs, id, "internal").await?;
            }
        }
        remove_spooled(&path);
        Ok(WorkOutcome::Complete)
    }
}

fn remove_spooled(path: &Path) {
    if let Err(err) = std::fs::remove_file(path)
        && err.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(error = %err, path = %path.display(), "removing a spooled export failed");
    }
}

/// Removes spooled files older than a day: left over from crashes, their
/// imports have expired anyway.
pub fn clean_spool(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let day = std::time::Duration::from_hours(24);
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|age| age > day));
        if old {
            remove_spooled(&entry.path());
        }
    }
}

/// Marks the import failed with error `code` and tells the user.
async fn fail(db: &PgPool, jobs: &riverqueue::Client, id: Uuid, code: &str) -> anyhow::Result<()> {
    let mut tx = db.begin().await?;
    let user_id: Option<Uuid> = sqlx::query_scalar(
        "UPDATE strava_import SET status = 'failed', error = $2
         WHERE id = $1 AND status = 'processing'
         RETURNING user_id",
    )
    .bind(id)
    .bind(code)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(user_id) = user_id {
        let outcome = ImportOutcome::Failed {
            error: code.to_owned(),
        };
        notify(&mut tx, jobs, user_id, id, outcome).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Tells the user that reading import `id` ended.
async fn notify(
    tx: &mut Transaction<'_, Postgres>,
    jobs: &riverqueue::Client,
    user_id: Uuid,
    id: Uuid,
    outcome: ImportOutcome,
) -> anyhow::Result<()> {
    let notification = Notification::ImportFinished(ImportFinished {
        import_id: id,
        source: ImportSource::StravaExport,
        outcome,
    });
    Notifier::create(tx, jobs, user_id, &notification).await?;
    Ok(())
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
    let row = load_row(&mut db, auth.user_id, id, false).await?;
    Ok(Json(to_response(&mut db, auth.user_id, row).await?))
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
    let deleted = sqlx::query("DELETE FROM strava_import WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(auth.user_id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if deleted == 0 {
        return Err(ApiError::not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, ToSchema)]
struct ApplyStravaImport {
    /// One entry per Strava bike that has rides; bikes without rides may be
    /// listed to create them anyway.
    bikes: Vec<BikeMapping>,
    /// Bike for rides that had no gear in Strava; absent or `null`: none.
    #[serde(default)]
    without_gear: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
struct MappedBike {
    key: String,
    /// The app bike the rides went to, `null` if unassigned.
    bike_id: Option<Uuid>,
    /// Whether the bike was created by this import.
    created: bool,
}

#[derive(Debug, Serialize, ToSchema)]
struct StravaImportResult {
    /// Rides stored.
    created: usize,
    /// Rides skipped because they were already there.
    duplicates: usize,
    /// Rides that overlap other activities, now in `/v1/activity-conflicts`.
    conflicts: usize,
    bikes: Vec<MappedBike>,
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
    let user_id = auth.user_id;
    let mut tx = state.db.begin().await?;
    let row = load_row(&mut tx, user_id, id, true).await?;
    let (ImportStatus::Ready, Some(SqlJson(bikes)), Some(SqlJson(rides))) =
        (row.status(), row.bikes, row.rides)
    else {
        return Err(ApiError::conflict("import_not_ready"));
    };

    // Validate the mapping against the export.
    let known: HashMap<&str, &ExportBike> = bikes.iter().map(|b| (b.key.as_str(), b)).collect();
    let mut seen = HashSet::new();
    for m in &req.bikes {
        if !known.contains_key(m.key.as_str()) {
            return Err(ApiError::invalid("unknown_bike_key"));
        }
        if !seen.insert(m.key.as_str()) {
            return Err(ApiError::invalid("duplicate_bike_key"));
        }
        match (m.action, m.bike_id) {
            (MappingAction::Assign, None) => return Err(ApiError::invalid("invalid_body")),
            (MappingAction::Assign, bike) => activities::check_bike(&mut tx, user_id, bike).await?,
            (_, Some(_)) => return Err(ApiError::invalid("invalid_body")),
            _ => {}
        }
    }
    if rides
        .iter()
        .filter_map(|r| r.gear.as_deref())
        .any(|g| !seen.contains(g))
    {
        return Err(ApiError::invalid("missing_bike_mapping"));
    }
    activities::check_bike(&mut tx, user_id, req.without_gear).await?;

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
                        r.started_at + Duration::seconds_f64(r.elapsed_time.max(r.moving_time))
                    })
                    .max();
                let retired_at = m.retired.then(|| {
                    end_of_last_ride.unwrap_or_else(OffsetDateTime::now_utc) + Duration::SECOND
                });
                let id = create_bike(&mut tx, user_id, export, retired_at).await?;
                if retired_at.is_none() {
                    new_active.push((id, last));
                }
                Some(id)
            }
        };
        if let (Some(bike), Some(gear_id)) = (bike_id, &export.gear_id) {
            sqlx::query(
                "INSERT INTO bike_profile (component_id, strava_gear_id) VALUES ($1, $2)
                 ON CONFLICT (component_id) DO UPDATE
                 SET strava_gear_id = COALESCE(bike_profile.strava_gear_id, EXCLUDED.strava_gear_id)",
            )
            .bind(bike)
            .bind(gear_id)
            .execute(&mut *tx)
            .await?;
        }
        target.insert(m.key.clone(), bike_id);
        mapped.push(MappedBike {
            key: m.key.clone(),
            bike_id,
            created: m.action == MappingAction::Create,
        });
    }

    // Rides, oldest first: duplicates are skipped, overlaps parked as conflicts.
    activities::lock_user(&mut tx, user_id).await?;
    let (mut created, mut duplicates, mut parked) = (0, 0, 0);
    let mut ordered: Vec<&ExportRide> = rides.iter().collect();
    ordered.sort_by_key(|r| r.started_at);
    for ride in ordered {
        let bike_id = match &ride.gear {
            Some(gear) => target[gear],
            None => req.without_gear,
        };
        let new = NewActivity {
            bike_id,
            r#type: ride.r#type.into(),
            name: ride
                .name
                .as_deref()
                .map(|n| n.trim().chars().take(MAX_NAME_LEN).collect()),
            started_at: ride.started_at,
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
        };
        // Implausible values (e.g. a GPS glitch of 10 000 km) are left out
        // rather than failing the whole import.
        let Ok(new) = new.validated() else { continue };
        match activities::find_clash(&mut tx, user_id, &new, None).await? {
            Clash::Duplicate(_) => duplicates += 1,
            Clash::Overlap(_) => {
                conflicts::park(&mut tx, user_id, &new).await?;
                parked += 1;
            }
            Clash::None => {
                new.insert(&mut tx, user_id).await?;
                conflicts::forget(&mut tx, user_id, &new).await?;
                created += 1;
            }
        }
    }

    if activities::default_bike(&mut tx, user_id).await?.is_none()
        && let Some((bike, _)) = new_active.iter().max_by_key(|(_, last)| *last)
    {
        sqlx::query("UPDATE bike_profile SET is_default = true WHERE component_id = $1")
            .bind(bike)
            .execute(&mut *tx)
            .await?;
    }

    sqlx::query("DELETE FROM strava_import WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(StravaImportResult {
        created,
        duplicates,
        conflicts: parked,
        bikes: mapped,
    }))
}

/// Creates a bike from the export, with a bike profile.
async fn create_bike(
    db: &mut PgConnection,
    user_id: Uuid,
    export: &ExportBike,
    retired_at: Option<OffsetDateTime>,
) -> Result<Uuid, ApiError> {
    let short = |s: &str| s.trim().chars().take(MAX_NAME_LEN).collect::<String>();
    let fields = Fields::from_new(NewFields {
        name: short(&export.key),
        brand: export.brand.as_deref().map(short),
        model: export.model.as_deref().map(short),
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
        .bind(retired_at)
        .execute(&mut *db)
        .await?;
    sqlx::query("INSERT INTO bike_profile (component_id, is_default) VALUES ($1, false)")
        .bind(id)
        .execute(&mut *db)
        .await?;
    Ok(id)
}

/// A count for an `int4` column; no export comes near `i32::MAX` files.
fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}
