//! Imports waiting in `strava_import`, from upload to being applied.

use domain::timestamp::Timestamp;
use import::strava::{Export, ExportBike, ExportRide};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool, types::Json as SqlJson};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::error::ApiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ImportStatus {
    /// The export is being read; ask again in a moment.
    Processing,
    /// Read; `summary` is there and the import can be applied.
    Ready,
    /// Could not be read; see `error`.
    Failed,
}

#[derive(sqlx::FromRow)]
pub(super) struct ImportRow {
    pub(super) id: Uuid,
    pub(super) status: ImportStatus,
    pub(super) error: Option<String>,
    pub(super) bikes: Option<SqlJson<Vec<ExportBike>>>,
    pub(super) rides: Option<SqlJson<Vec<ExportRide>>>,
    pub(super) not_rides: Option<i32>,
    pub(super) unreadable: Option<i32>,
    pub(super) implausible: Option<i32>,
    pub(super) files_total: Option<i32>,
    pub(super) files_done: Option<i32>,
    pub(super) created_at: OffsetDateTime,
    pub(super) expires_at: OffsetDateTime,
}

const IMPORT_COLUMNS: &str = "id, status, error, bikes, rides, not_rides, unreadable, \
     implausible, files_total, files_done, created_at, expires_at";

/// An import of the user that has not expired; `404` if there is none.
pub(super) async fn load(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<ImportRow, ApiError> {
    select(db, user_id, id, "").await
}

/// Like [`load`], and keeps others from changing it until the transaction
/// ends.
pub(super) async fn lock(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<ImportRow, ApiError> {
    select(db, user_id, id, "FOR UPDATE").await
}

async fn select(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    lock: &'static str,
) -> Result<ImportRow, ApiError> {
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

/// An import as the list shows it, without what the export holds.
#[derive(Debug, sqlx::FromRow, Serialize, ToSchema)]
pub struct StravaImportEntry {
    pub id: Uuid,
    pub status: ImportStatus,
    #[sqlx(try_from = "OffsetDateTime")]
    pub created_at: Timestamp,
    /// Unapplied imports are dropped after this.
    #[sqlx(try_from = "OffsetDateTime")]
    pub expires_at: Timestamp,
}

/// The user's imports that wait to be read or applied, newest first.
pub(super) async fn list(db: &PgPool, user_id: Uuid) -> sqlx::Result<Vec<StravaImportEntry>> {
    sqlx::query_as(
        "SELECT id, status, created_at, expires_at FROM strava_import
         WHERE user_id = $1 AND expires_at > now()
         ORDER BY created_at DESC, id DESC",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

/// Whether an export of the user is still being read.
pub(super) async fn is_running(db: &PgPool, user_id: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM strava_import
         WHERE user_id = $1 AND status = 'processing' AND expires_at > now())",
    )
    .bind(user_id)
    .fetch_one(db)
    .await
}

pub(super) fn import_running() -> ApiError {
    ApiError::conflict("import_running")
}

/// Deletes the imports nobody applied in time; returns how many.
pub(crate) async fn delete_expired(db: &PgPool) -> sqlx::Result<u64> {
    let deleted = sqlx::query("DELETE FROM strava_import WHERE expires_at <= now()")
        .execute(db)
        .await?;
    Ok(deleted.rows_affected())
}

/// Adds an import that waits to be read, and drops expired ones of the user.
/// `409 import_running` if the user has one already.
pub(super) async fn create(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    // An expired one would still count as the running one.
    sqlx::query("DELETE FROM strava_import WHERE user_id = $1 AND expires_at <= now()")
        .bind(user_id)
        .execute(&mut *db)
        .await?;
    sqlx::query("INSERT INTO strava_import (id, user_id) VALUES ($1, $2)")
        .bind(id)
        .bind(user_id)
        .execute(db)
        .await
        .map_err(|err| match &err {
            sqlx::Error::Database(e) if e.is_unique_violation() => import_running(),
            _ => err.into(),
        })?;
    Ok(())
}

/// The user's imports whose export waits to be read or is being read.
pub(crate) async fn unread(db: &mut PgConnection, user_id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT id FROM strava_import WHERE user_id = $1 AND status = 'processing'")
        .bind(user_id)
        .fetch_all(db)
        .await
}

/// Whether the import is still there and waits to be read.
pub(super) async fn is_processing(db: &PgPool, id: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM strava_import WHERE id = $1 AND status = 'processing')",
    )
    .bind(id)
    .fetch_one(db)
    .await
}

/// Notes how many of the export's files are read.
pub(super) async fn set_progress(
    db: &PgPool,
    id: Uuid,
    done: usize,
    total: usize,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE strava_import SET files_total = $2, files_done = $3 WHERE id = $1")
        .bind(id)
        .bind(count(total))
        .bind(count(done))
        .execute(db)
        .await?;
    Ok(())
}

/// Stores what the export holds; the import is ready to apply. Returns its
/// user, `None` if it was discarded meanwhile.
pub(super) async fn finish(
    db: &mut PgConnection,
    id: Uuid,
    export: &Export,
    implausible: usize,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE strava_import
         SET status = 'ready', bikes = $2, rides = $3, not_rides = $4, unreadable = $5,
             implausible = $6
         WHERE id = $1 AND status = 'processing'
         RETURNING user_id",
    )
    .bind(id)
    .bind(SqlJson(&export.bikes))
    .bind(SqlJson(&export.rides))
    .bind(count(export.not_rides))
    .bind(count(export.unreadable))
    .bind(count(implausible))
    .fetch_optional(db)
    .await
}

/// Marks the import failed with error `code`. Returns its user, `None` if it
/// is not being read any more.
pub(super) async fn fail(
    db: &mut PgConnection,
    id: Uuid,
    code: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE strava_import SET status = 'failed', error = $2
         WHERE id = $1 AND status = 'processing'
         RETURNING user_id",
    )
    .bind(id)
    .bind(code)
    .fetch_optional(db)
    .await
}

/// Discards an import of the user; `false` if there is none.
pub(super) async fn discard(db: &PgPool, user_id: Uuid, id: Uuid) -> Result<bool, sqlx::Error> {
    let deleted = sqlx::query("DELETE FROM strava_import WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(db)
        .await?
        .rows_affected();
    Ok(deleted > 0)
}

/// Removes an import that was applied.
pub(super) async fn remove(db: &mut PgConnection, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM strava_import WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// A count for an `int4` column; no export comes near `i32::MAX` files.
fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}
