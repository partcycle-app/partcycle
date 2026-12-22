//! Mounts: a component hangs on another component for a time interval.
//!
//! Nesting (cassette on rear wheel on bike) and rotation (a wheel moving
//! between bikes, chains taking turns) are the same mechanism. The database
//! rejects overlapping mounts and double-booked slots; this module adds the
//! checks it cannot express: ownership, that the slot exists on the parent's
//! type and takes the child's type (table `slot`), retired components and
//! cycles.
//!
//! Besides plain CRUD on `/v1/mounts` (to record or correct history), the
//! actions `mount`, `unmount`, `replace` and `disassemble` on a component
//! cover the everyday cases in one transaction each. An unmounted component
//! is "in stock"; whatever hangs on it comes along. Moving a part to another
//! bike is `unmount` and `mount`, both may use the same time: intervals are
//! half-open, so a ride at exactly that time counts once, for the new place.

use axum::{Json, extract::State, http::StatusCode};
use domain::{part::ComponentType, timestamp::Timestamp};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgExecutor, postgres::PgDatabaseError};
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentUser,
    components::{Component, load_component},
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
    fields::nullable,
    pagination::{Page, PageParams, parse_time_id, time_id_key},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(create_mount))
        .routes(routes!(get_mount, update_mount, delete_mount))
        .routes(routes!(list_component_mounts))
        .routes(routes!(mount_component))
        .routes(routes!(unmount_component))
        .routes(routes!(replace_component))
        .routes(routes!(disassemble_component))
}

/// One interval during which a component hung on a parent.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct Mount {
    pub id: Uuid,
    /// The mounted component.
    pub component_id: Uuid,
    /// The bike or component it hangs on.
    pub parent_id: Uuid,
    #[schema(example = "bearing_left")]
    pub slot: String,
    pub mounted_at: Timestamp,
    /// `null` while the component is still mounted.
    pub unmounted_at: Option<Timestamp>,
}

#[derive(sqlx::FromRow)]
struct MountRow {
    id: Uuid,
    component_id: Uuid,
    parent_id: Uuid,
    slot: String,
    mounted_at: OffsetDateTime,
    unmounted_at: Option<OffsetDateTime>,
}

impl From<MountRow> for Mount {
    fn from(row: MountRow) -> Self {
        Self {
            id: row.id,
            component_id: row.component_id,
            parent_id: row.parent_id,
            slot: row.slot,
            mounted_at: row.mounted_at.into(),
            unmounted_at: row.unmounted_at.map(Timestamp),
        }
    }
}

const MOUNT_COLUMNS: &str =
    "m.id, m.child_id AS component_id, m.parent_id, m.slot, m.mounted_at, m.unmounted_at";

/// Loads a mount of the user's components, with `lock` locking it.
async fn load_mount(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    lock: bool,
) -> Result<MountRow, ApiError> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {MOUNT_COLUMNS} FROM mount m WHERE m.id = $1 AND m.user_id = $2 {}",
        if lock { "FOR UPDATE OF m" } else { "" }
    )))
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(ApiError::not_found)
}

/// The open mount of a component, if any.
async fn open_mount(db: &mut PgConnection, child: Uuid) -> Result<Option<MountRow>, ApiError> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {MOUNT_COLUMNS} FROM mount m WHERE m.child_id = $1 AND m.unmounted_at IS NULL"
    )))
    .bind(child)
    .fetch_optional(db)
    .await?)
}

/// Locks a component of the user and returns its type and retirement.
/// `None` if it does not exist or belongs to someone else.
async fn lock_component(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<(ComponentType, Option<OffsetDateTime>)>, ApiError> {
    Ok(sqlx::query_as(
        "SELECT type, retired_at FROM component WHERE id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?)
}

/// A planned mount, checked by [`validate`] before it is written.
struct Planned {
    child: Uuid,
    parent: Uuid,
    slot: String,
    from: OffsetDateTime,
    until: Option<OffsetDateTime>,
}

/// Checks everything the database cannot. The child must already be known to
/// belong to the user (it comes from the path, so a miss is a `404`).
async fn validate(db: &mut PgConnection, user_id: Uuid, plan: &Planned) -> Result<(), ApiError> {
    let (child_type, child_retired) = lock_component(db, user_id, plan.child)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if child_type == ComponentType::Bike {
        return Err(ApiError::invalid("bike_not_mountable"));
    }
    let (parent_type, parent_retired) = lock_component(db, user_id, plan.parent)
        .await?
        .ok_or(ApiError::invalid("unknown_parent"))?;

    // Some bike slots exist only on some bike types (a rear shock only on
    // a full suspension bike); a bike without a type has none of them.
    let fits: Option<(ComponentType, bool)> = sqlx::query_as(
        "SELECT s.child_type,
                s.bike_types IS NULL OR COALESCE(bp.bike_type = ANY (s.bike_types), false)
         FROM slot s
         LEFT JOIN bike_profile bp ON bp.component_id = $3
         WHERE s.parent_type = $1 AND s.key = $2",
    )
    .bind(parent_type)
    .bind(&plan.slot)
    .bind(plan.parent)
    .fetch_optional(&mut *db)
    .await?;
    match fits {
        None | Some((_, false)) => return Err(ApiError::invalid("invalid_slot")),
        Some((t, _)) if t != child_type => return Err(ApiError::invalid("slot_type_mismatch")),
        Some(_) => {}
    }

    if plan.until.is_some_and(|until| until <= plan.from) {
        return Err(ApiError::invalid("invalid_interval"));
    }
    // A retired component can keep its history, but not hang anywhere after retirement.
    for retired in [child_retired, parent_retired].into_iter().flatten() {
        if plan.until.is_none_or(|until| until > retired) {
            return Err(ApiError::conflict("component_retired"));
        }
    }

    // No cycles: the child must not be the parent or one of its ancestors,
    // at any time. UNION (not UNION ALL) stops on existing cycles.
    let cycle: bool = sqlx::query_scalar(
        "WITH RECURSIVE up (id) AS (
             SELECT $1::uuid
           UNION
             SELECT m.parent_id FROM mount m JOIN up ON m.child_id = up.id
         )
         SELECT EXISTS (SELECT 1 FROM up WHERE id = $2)",
    )
    .bind(plan.parent)
    .bind(plan.child)
    .fetch_one(&mut *db)
    .await?;
    if cycle {
        return Err(ApiError::conflict("mount_cycle"));
    }
    Ok(())
}

async fn insert(db: &mut PgConnection, user_id: Uuid, plan: Planned) -> Result<Mount, ApiError> {
    validate(db, user_id, &plan).await?;
    let row: MountRow = sqlx::query_as(
        "INSERT INTO mount (user_id, child_id, parent_id, slot, mounted_at, unmounted_at)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, child_id AS component_id, parent_id, slot, mounted_at, unmounted_at",
    )
    .bind(user_id)
    .bind(plan.child)
    .bind(plan.parent)
    .bind(&plan.slot)
    .bind(plan.from)
    .bind(plan.until)
    .fetch_one(&mut *db)
    .await
    .map_err(mount_error)?;
    Ok(row.into())
}

/// Mounts a component, for use by other modules (e.g. create with mount).
pub(crate) async fn mount(
    db: &mut PgConnection,
    user_id: Uuid,
    child: Uuid,
    parent: Uuid,
    slot: String,
    at: OffsetDateTime,
) -> Result<Mount, ApiError> {
    insert(
        db,
        user_id,
        Planned {
            child,
            parent,
            slot,
            from: at,
            until: None,
        },
    )
    .await
}

/// Closes every open mount of the component, as child and as parent, at `at`.
pub(crate) async fn close_all(
    db: impl PgExecutor<'_>,
    id: Uuid,
    at: OffsetDateTime,
) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE mount SET unmounted_at = $2
         WHERE (child_id = $1 OR parent_id = $1) AND unmounted_at IS NULL",
    )
    .bind(id)
    .bind(at)
    .execute(db)
    .await
    .map_err(mount_error)?;
    Ok(())
}

/// Maps violations of the mount constraints to client errors.
fn mount_error(err: sqlx::Error) -> ApiError {
    if let Some(db) = err.as_database_error()
        && let Some(pg) = db.try_downcast_ref::<PgDatabaseError>()
    {
        match pg.constraint() {
            Some("mount_interval_valid") => return ApiError::invalid("invalid_interval"),
            Some("mount_child_no_overlap") => return ApiError::conflict("mount_overlap"),
            Some("mount_slot_no_overlap") => return ApiError::conflict("slot_occupied"),
            _ => {}
        }
    }
    err.into()
}

/// Closes the open mount of a component at `at`. Returns `false` if it had none.
async fn close(db: &mut PgConnection, child: Uuid, at: OffsetDateTime) -> Result<bool, ApiError> {
    let closed = sqlx::query(
        "UPDATE mount SET unmounted_at = $2 WHERE child_id = $1 AND unmounted_at IS NULL",
    )
    .bind(child)
    .bind(at)
    .execute(db)
    .await
    .map_err(mount_error)?
    .rows_affected();
    Ok(closed > 0)
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateMount {
    component_id: Uuid,
    parent_id: Uuid,
    /// A slot of the parent's type that takes this component's type
    /// (see `/v1/component-types`).
    #[schema(example = "chain")]
    slot: String,
    mounted_at: Timestamp,
    /// Omit for a mount that is still in place.
    #[serde(default)]
    unmounted_at: Option<Timestamp>,
}

const MOUNT_ERRORS: &str = "Mount rejected: `unknown_parent`, `invalid_slot` (no such slot on the parent, or not on this bike type), `slot_type_mismatch`, `invalid_interval` or `bike_not_mountable` (422)";

/// Record a mount.
///
/// Mainly for entering history. For the current state, the actions
/// `mount`, `unmount` and `replace` on a component are simpler.
#[utoipa::path(
    post,
    path = "/mounts",
    tag = "mounts",
    request_body = CreateMount,
    responses(
        (status = 201, description = "Created", body = Mount),
        (status = 409, description = "`mount_overlap`, `slot_occupied`, `mount_cycle` or `component_retired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = MOUNT_ERRORS, body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_mount(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateMount>,
) -> Result<(StatusCode, Json<Mount>), ApiError> {
    let mut tx = state.db.begin().await?;
    let plan = Planned {
        child: req.component_id,
        parent: req.parent_id,
        slot: req.slot,
        from: req.mounted_at.0,
        until: req.unmounted_at.map(|t| t.0),
    };
    let mount = insert(&mut tx, auth.user_id, plan).await.map_err(|err| {
        // The component comes from the body here, so a miss is a validation error.
        match err {
            ApiError::Client { status, .. } if status == StatusCode::NOT_FOUND => {
                ApiError::invalid("unknown_component")
            }
            other => other,
        }
    })?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(mount)))
}

/// Get a mount.
#[utoipa::path(
    get,
    path = "/mounts/{id}",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Mount id")),
    responses(
        (status = 200, description = "The mount", body = Mount),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_mount(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<Mount>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(
        load_mount(&mut db, auth.user_id, id, false).await?.into(),
    ))
}

#[derive(Debug, Deserialize, ToSchema)]
struct UpdateMount {
    slot: Option<String>,
    mounted_at: Option<Timestamp>,
    /// `null` reopens the mount.
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Timestamp>)]
    unmounted_at: Option<Option<Timestamp>>,
}

/// Correct a mount (JSON merge patch).
#[utoipa::path(
    patch,
    path = "/mounts/{id}",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Mount id")),
    request_body = UpdateMount,
    responses(
        (status = 200, description = "Updated", body = Mount),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`mount_overlap`, `slot_occupied` or `component_retired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_slot`, `slot_type_mismatch` or `invalid_interval`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_mount(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UpdateMount>,
) -> Result<Json<Mount>, ApiError> {
    let mut tx = state.db.begin().await?;
    let row = load_mount(&mut tx, auth.user_id, id, true).await?;
    let plan = Planned {
        child: row.component_id,
        parent: row.parent_id,
        slot: req.slot.unwrap_or(row.slot),
        from: req.mounted_at.map_or(row.mounted_at, |t| t.0),
        until: req
            .unmounted_at
            .map_or(row.unmounted_at, |t| t.map(|t| t.0)),
    };
    validate(&mut tx, auth.user_id, &plan).await?;
    let row: MountRow = sqlx::query_as(
        "UPDATE mount SET slot = $2, mounted_at = $3, unmounted_at = $4 WHERE id = $1
         RETURNING id, child_id AS component_id, parent_id, slot, mounted_at, unmounted_at",
    )
    .bind(id)
    .bind(&plan.slot)
    .bind(plan.from)
    .bind(plan.until)
    .fetch_one(&mut *tx)
    .await
    .map_err(mount_error)?;
    tx.commit().await?;
    Ok(Json(row.into()))
}

/// Delete a mount, e.g. one entered by mistake.
#[utoipa::path(
    delete,
    path = "/mounts/{id}",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Mount id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_mount(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    let deleted = sqlx::query("DELETE FROM mount WHERE id = $1 AND user_id = $2")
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

/// Mount history of a component.
#[utoipa::path(
    get,
    path = "/components/{id}/mounts",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Component id"), PageParams),
    responses(
        (status = 200, description = "Mounts, newest first", body = Page<Mount>),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_component_mounts(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<Mount>>, ApiError> {
    let limit = page.limit()?;
    let after = parse_time_id(&page)?;

    let mut db = state.db.acquire().await?;
    let owned: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM component WHERE id = $1 AND user_id = $2)",
    )
    .bind(id)
    .bind(auth.user_id)
    .fetch_one(&mut *db)
    .await?;
    if !owned {
        return Err(ApiError::not_found());
    }

    let rows: Vec<MountRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {MOUNT_COLUMNS} FROM mount m
         WHERE m.child_id = $1
           AND ($2::timestamptz IS NULL OR (m.mounted_at, m.id) < ($2, $3))
         ORDER BY m.mounted_at DESC, m.id DESC
         LIMIT $4"
    )))
    .bind(id)
    .bind(after.map(|(at, _)| at))
    .bind(after.map(|(_, id)| id))
    .bind(i64::from(limit) + 1)
    .fetch_all(&mut *db)
    .await?;

    let mounts: Vec<Mount> = rows.into_iter().map(Mount::from).collect();
    Ok(Json(Page::new(mounts, limit, |m| {
        time_id_key(m.mounted_at.0, m.id)
    })))
}

#[derive(Debug, Deserialize, ToSchema)]
struct MountComponent {
    /// The bike or component to hang it on.
    parent_id: Uuid,
    /// A slot of the parent's type that takes this component's type
    /// (see `/v1/component-types`).
    #[schema(example = "rear_wheel")]
    slot: String,
    /// When it was mounted.
    at: Timestamp,
}

/// Mount a component from stock.
///
/// The component must not be mounted; to put it on another bike, `unmount`
/// it first (the same `at` is fine). Whatever hangs on it comes along.
#[utoipa::path(
    post,
    path = "/components/{id}/mount",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Component id")),
    request_body = MountComponent,
    responses(
        (status = 200, description = "The mounted component", body = Component),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`already_mounted`, `mount_overlap`, `slot_occupied`, `mount_cycle` or `component_retired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = MOUNT_ERRORS, body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn mount_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<MountComponent>,
) -> Result<Json<Component>, ApiError> {
    let mut tx = state.db.begin().await?;
    lock_component(&mut tx, auth.user_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if open_mount(&mut tx, id).await?.is_some() {
        return Err(ApiError::conflict("already_mounted"));
    }
    mount(&mut tx, auth.user_id, id, req.parent_id, req.slot, req.at.0).await?;
    let component = load_component(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(Json(component))
}

#[derive(Debug, Deserialize, ToSchema)]
struct UnmountComponent {
    /// When it came off.
    at: Timestamp,
}

/// Take a component off its parent.
#[utoipa::path(
    post,
    path = "/components/{id}/unmount",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Component id")),
    request_body = UnmountComponent,
    responses(
        (status = 200, description = "The unmounted component", body = Component),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`not_mounted`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_interval`: `at` is not after the mount began", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn unmount_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UnmountComponent>,
) -> Result<Json<Component>, ApiError> {
    let mut tx = state.db.begin().await?;
    lock_component(&mut tx, auth.user_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if !close(&mut tx, id, req.at.0).await? {
        return Err(ApiError::conflict("not_mounted"));
    }
    let component = load_component(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(Json(component))
}

#[derive(Debug, Deserialize, ToSchema)]
struct ReplaceComponent {
    /// A component of the same type from stock (not mounted) that takes the place.
    replacement_id: Uuid,
    /// When the swap happened.
    at: Timestamp,
    /// Also retire the replaced component at `at`, e.g. a worn-out chain.
    #[serde(default)]
    retire: bool,
}

#[derive(Debug, Serialize, ToSchema)]
struct Replacement {
    /// The component that came off.
    replaced: Component,
    /// The component now in its place.
    replacement: Component,
}

/// Replace a component with another one in the same place.
///
/// Unmounts this component and mounts the replacement on the same parent and
/// slot at `at`, in one transaction. Use it for swapping worn parts and for
/// rotating chains.
#[utoipa::path(
    post,
    path = "/components/{id}/replace",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Component to replace")),
    request_body = ReplaceComponent,
    responses(
        (status = 200, description = "Both components after the swap", body = Replacement),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`not_mounted`, `already_mounted` (replacement), `mount_overlap`, `mount_cycle` or `component_retired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`unknown_replacement`, `type_mismatch` or `invalid_interval`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn replace_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<ReplaceComponent>,
) -> Result<Json<Replacement>, ApiError> {
    let at = req.at.0;
    let mut tx = state.db.begin().await?;
    let (old_type, _) = lock_component(&mut tx, auth.user_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if req.replacement_id == id {
        return Err(ApiError::invalid("unknown_replacement"));
    }
    let (new_type, _) = lock_component(&mut tx, auth.user_id, req.replacement_id)
        .await?
        .ok_or(ApiError::invalid("unknown_replacement"))?;
    if old_type != new_type {
        return Err(ApiError::invalid("type_mismatch"));
    }
    let place = open_mount(&mut tx, id)
        .await?
        .ok_or(ApiError::conflict("not_mounted"))?;
    if open_mount(&mut tx, req.replacement_id).await?.is_some() {
        return Err(ApiError::conflict("already_mounted"));
    }

    close(&mut tx, id, at).await?;
    mount(
        &mut tx,
        auth.user_id,
        req.replacement_id,
        place.parent_id,
        place.slot,
        at,
    )
    .await?;
    if req.retire {
        sqlx::query("UPDATE component SET retired_at = $2 WHERE id = $1")
            .bind(id)
            .bind(at)
            .execute(&mut *tx)
            .await?;
        close_all(&mut *tx, id, at).await?;
    }

    let replaced = load_component(&mut tx, auth.user_id, id).await?;
    let replacement = load_component(&mut tx, auth.user_id, req.replacement_id).await?;
    tx.commit().await?;
    Ok(Json(Replacement {
        replaced,
        replacement,
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
struct DisassembleComponent {
    /// When it was taken apart.
    at: Timestamp,
}

/// Take a component apart.
///
/// Unmounts everything that hangs on it, at any depth, at `at`. The component
/// itself stays where it is. Works on bikes too, e.g. to strip a frame.
#[utoipa::path(
    post,
    path = "/components/{id}/disassemble",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Component or bike id")),
    request_body = DisassembleComponent,
    responses(
        (status = 200, description = "The parts that came off, now in stock", body = Page<Component>),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_interval`: `at` is not after a part was mounted", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn disassemble_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<DisassembleComponent>,
) -> Result<Json<Page<Component>>, ApiError> {
    let mut tx = state.db.begin().await?;
    lock_component(&mut tx, auth.user_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    // Everything currently mounted below the component, any depth.
    let parts: Vec<Uuid> = sqlx::query_scalar(
        "WITH RECURSIVE below (id) AS (
             SELECT m.child_id FROM mount m WHERE m.parent_id = $1 AND m.unmounted_at IS NULL
           UNION
             SELECT m.child_id FROM mount m JOIN below b ON m.parent_id = b.id
             WHERE m.unmounted_at IS NULL
         )
         SELECT id FROM below ORDER BY id",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    for part in &parts {
        close(&mut tx, *part, req.at.0).await?;
    }
    let mut components = Vec::with_capacity(parts.len());
    for part in parts {
        components.push(load_component(&mut tx, auth.user_id, part).await?);
    }
    tx.commit().await?;
    Ok(Json(Page::single(components)))
}
