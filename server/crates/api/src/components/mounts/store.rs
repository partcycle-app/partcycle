//! Loading, checking and changing mounts in the database.

use domain::{part::ComponentType, timestamp::Timestamp};
use serde::Serialize;
use sqlx::{PgConnection, PgExecutor, postgres::PgDatabaseError};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::error::ApiError;

/// One interval during which a component hung on a parent.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct Mount {
    pub id: Uuid,
    /// The mounted component.
    pub component_id: Uuid,
    /// The bike or component it hangs on.
    pub parent_id: Uuid,
    /// `null` for an ended mount directly on a bike whose place is unknown.
    #[schema(example = "bearing_left")]
    pub slot: Option<String>,
    pub mounted_at: Timestamp,
    /// `null` while the component is still mounted.
    pub unmounted_at: Option<Timestamp>,
    /// Since when the part was on the same bike before `mounted_at` already,
    /// e.g. a cassette that is older than its wheel. What it hung on then is
    /// unknown: that time is a mount of its own, directly on the bike and
    /// without a slot. `null` if there is none.
    pub on_bike_since: Option<Timestamp>,
}

#[derive(sqlx::FromRow)]
struct MountRow {
    id: Uuid,
    component_id: Uuid,
    parent_id: Uuid,
    slot: Option<String>,
    mounted_at: OffsetDateTime,
    unmounted_at: Option<OffsetDateTime>,
    on_bike_since: Option<OffsetDateTime>,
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
            on_bike_since: row.on_bike_since.map(Timestamp),
        }
    }
}

const MOUNT_COLUMNS: &str = "m.id, m.child_id AS component_id, m.parent_id, m.slot, m.mounted_at, m.unmounted_at, \
     (SELECT e.since FROM earlier_mount e WHERE e.mount_id = m.id) AS on_bike_since";

/// Loads a mount of the user's components, with `lock` locking it.
pub async fn load(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    lock: bool,
) -> Result<Mount, ApiError> {
    let row: MountRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {MOUNT_COLUMNS} FROM mount m WHERE m.id = $1 AND m.user_id = $2 {}",
        if lock { "FOR UPDATE OF m" } else { "" }
    )))
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(ApiError::not_found)?;
    Ok(row.into())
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

/// A planned mount, checked by `validate` before it is written.
pub struct Planned {
    pub child: Uuid,
    pub parent: Uuid,
    /// See [`Mount::slot`].
    pub slot: Option<String>,
    pub from: OffsetDateTime,
    pub until: Option<OffsetDateTime>,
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

    if let Some(slot) = &plan.slot {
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
        .bind(slot)
        .bind(plan.parent)
        .fetch_optional(&mut *db)
        .await?;
        match fits {
            None | Some((_, false)) => return Err(ApiError::invalid("invalid_slot")),
            Some((t, _)) if t != child_type => return Err(ApiError::invalid("slot_type_mismatch")),
            Some(_) => {}
        }
    } else if parent_type != ComponentType::Bike || plan.until.is_none() {
        // Only of a time that is over the place may be unknown, on a bike.
        return Err(ApiError::invalid("invalid_slot"));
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

pub async fn insert(
    db: &mut PgConnection,
    user_id: Uuid,
    plan: Planned,
) -> Result<Mount, ApiError> {
    validate(db, user_id, &plan).await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO mount (user_id, child_id, parent_id, slot, mounted_at, unmounted_at)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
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
    load(db, user_id, id, false).await
}

/// Mounts a component from `at` on, without end.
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
            slot: Some(slot),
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

/// Writes a changed mount: `plan` replaces what is stored under `id`.
pub async fn update(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    plan: &Planned,
) -> Result<(), ApiError> {
    validate(&mut *db, user_id, plan).await?;
    sqlx::query("UPDATE mount SET slot = $2, mounted_at = $3, unmounted_at = $4 WHERE id = $1")
        .bind(id)
        .bind(&plan.slot)
        .bind(plan.from)
        .bind(plan.until)
        .execute(db)
        .await
        .map_err(mount_error)?;
    Ok(())
}

/// The time a part was on the bike before one of its mounts, see
/// [`Mount::on_bike_since`].
#[derive(sqlx::FromRow)]
pub struct Earlier {
    /// The mount it came before.
    mount_id: Uuid,
    id: Uuid,
    child_id: Uuid,
    bike_id: Uuid,
    pub since: OffsetDateTime,
}

/// Takes the earlier mounts of `mounts` away while those move: the two share
/// a moment and must never overlap. [`put_earlier`] puts them back.
pub async fn take_earlier(
    db: &mut PgConnection,
    mounts: &[Uuid],
) -> Result<Vec<Earlier>, ApiError> {
    Ok(sqlx::query_as(
        "DELETE FROM mount m USING earlier_mount e
         WHERE e.mount_id = ANY ($1) AND m.id = e.id
         RETURNING e.mount_id, m.id, m.child_id, e.bike_id, e.since",
    )
    .bind(mounts)
    .fetch_all(db)
    .await?)
}

/// Puts an earlier mount back, now until `until`, where the later one begins.
pub async fn put_earlier(
    db: &mut PgConnection,
    user_id: Uuid,
    earlier: &Earlier,
    until: OffsetDateTime,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO mount (id, user_id, child_id, parent_id, mounted_at, unmounted_at)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(earlier.id)
    .bind(user_id)
    .bind(earlier.child_id)
    .bind(earlier.bike_id)
    .bind(earlier.since)
    .bind(until)
    .execute(db)
    .await
    .map_err(mount_error)?;
    Ok(())
}

/// Records that the part of `plan` was on the bike before, since `since`: the
/// bike that its parent is on when the mount begins.
pub async fn insert_earlier(
    db: &mut PgConnection,
    user_id: Uuid,
    plan: &Planned,
    since: OffsetDateTime,
) -> Result<(), ApiError> {
    let bike: Option<Uuid> =
        sqlx::query_scalar("SELECT bike_id FROM part_on_bike(ARRAY[$1]) WHERE during @> $2")
            .bind(plan.parent)
            .bind(plan.from)
            .fetch_optional(&mut *db)
            .await?;
    let earlier = Planned {
        child: plan.child,
        parent: bike.ok_or(ApiError::invalid("not_on_bike"))?,
        slot: None,
        from: since,
        until: Some(plan.from),
    };
    insert(db, user_id, earlier).await?;
    Ok(())
}

/// Like `update`, and the part that came off when this one went on
/// (`was_from`) comes off at the new time too.
pub async fn update_with_replaced(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    plan: &Planned,
    was_from: OffsetDateTime,
) -> Result<(), ApiError> {
    let replaced: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, child_id FROM mount
         WHERE parent_id = $1 AND slot = $2 AND unmounted_at = $3 AND user_id = $4
         FOR UPDATE",
    )
    .bind(plan.parent)
    .bind(&plan.slot)
    .bind(was_from)
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?;
    let Some((replaced, part)) = replaced else {
        return update(db, user_id, id, plan).await;
    };
    // The two must never overlap, so the one that gives way goes first.
    if plan.from < was_from {
        end_at(&mut *db, user_id, replaced, part, was_from, plan.from).await?;
        update(db, user_id, id, plan).await
    } else {
        update(&mut *db, user_id, id, plan).await?;
        end_at(db, user_id, replaced, part, was_from, plan.from).await
    }
}

/// Moves the end of a part's mount from `was` to `at`. If the part was
/// retired then, so do its retirement and what came off it with that.
async fn end_at(
    db: &mut PgConnection,
    user_id: Uuid,
    mount: Uuid,
    part: Uuid,
    was: OffsetDateTime,
    at: OffsetDateTime,
) -> Result<(), ApiError> {
    let (_, retired_at) = lock_component(&mut *db, user_id, part)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let retired_then = retired_at == Some(was);
    if !retired_then && retired_at.is_some_and(|retired| at > retired) {
        return Err(ApiError::conflict("component_retired"));
    }
    sqlx::query(
        "UPDATE mount SET unmounted_at = $2
         WHERE id = $1 OR ($3 AND parent_id = $4 AND unmounted_at = $5)",
    )
    .bind(mount)
    .bind(at)
    .bind(retired_then)
    .bind(part)
    .bind(was)
    .execute(&mut *db)
    .await
    .map_err(mount_error)?;
    if retired_then {
        sqlx::query("UPDATE component SET retired_at = $2 WHERE id = $1")
            .bind(part)
            .bind(at)
            .execute(db)
            .await?;
    }
    Ok(())
}

/// Moves the start of the mounts on `part`, at any depth, that began with its
/// own at `was`: they came with it. A part stays as it is if it came off by
/// `at`, or if it or its place was taken in between. One that was on the bike
/// before all that time (see [`Mount::on_bike_since`]) keeps its own day.
pub async fn move_parts(
    db: &mut PgConnection,
    user_id: Uuid,
    part: Uuid,
    was: OffsetDateTime,
    at: OffsetDateTime,
) -> Result<(), ApiError> {
    let along: Vec<Uuid> = sqlx::query_scalar(
        "WITH RECURSIVE along (id, child_id) AS (
             SELECT NULL::uuid, $1::uuid
           UNION
             SELECT m.id, m.child_id
             FROM along a JOIN mount m ON m.parent_id = a.child_id
             WHERE m.mounted_at = $2
               AND (m.unmounted_at IS NULL OR m.unmounted_at > $3)
               AND NOT EXISTS (
                   SELECT 1 FROM mount o
                   WHERE o.id <> m.id
                     AND (o.child_id = m.child_id
                          OR (o.parent_id = m.parent_id AND o.slot = m.slot))
                     AND o.mounted_at < $2 AND COALESCE(o.unmounted_at, 'infinity') > $3
                     AND NOT EXISTS (SELECT 1 FROM earlier_mount e
                                     WHERE e.mount_id = m.id AND e.id = o.id))
         )
         SELECT id FROM along WHERE id IS NOT NULL",
    )
    .bind(part)
    .bind(was)
    .bind(at)
    .fetch_all(&mut *db)
    .await?;
    let earlier = take_earlier(&mut *db, &along).await?;
    for mount in along {
        let earlier = earlier.iter().find(|e| e.mount_id == mount);
        // With the wheel there first, all its time was on the wheel.
        let from = earlier.map_or(at, |e| e.since.max(at));
        sqlx::query("UPDATE mount SET mounted_at = $2 WHERE id = $1")
            .bind(mount)
            .bind(from)
            .execute(&mut *db)
            .await
            .map_err(mount_error)?;
        if let Some(earlier) = earlier.filter(|e| e.since < from) {
            put_earlier(&mut *db, user_id, earlier, from).await?;
        }
    }
    Ok(())
}

/// Deletes a mount of the user; `404` if there is none.
pub async fn delete(db: impl PgExecutor<'_>, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let deleted = sqlx::query("DELETE FROM mount WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(db)
        .await?
        .rows_affected();
    if deleted == 0 {
        return Err(ApiError::not_found());
    }
    Ok(())
}

/// The mounts of a component, newest first, those after `after` (time and
/// id), at most `limit`.
pub async fn history(
    db: &mut PgConnection,
    id: Uuid,
    after: Option<(OffsetDateTime, Uuid)>,
    limit: i64,
) -> Result<Vec<Mount>, ApiError> {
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
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(Mount::from).collect())
}

/// Mounts a component of the user that is in stock.
pub async fn mount_from_stock(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    parent: Uuid,
    slot: String,
    at: OffsetDateTime,
) -> Result<(), ApiError> {
    lock_component(&mut *db, user_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if open_mount(&mut *db, id).await?.is_some() {
        return Err(ApiError::conflict("already_mounted"));
    }
    mount(db, user_id, id, parent, slot, at).await?;
    Ok(())
}

/// Takes a component of the user off its parent.
pub async fn unmount(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    at: OffsetDateTime,
) -> Result<(), ApiError> {
    lock_component(&mut *db, user_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if !close(db, id, at).await? {
        return Err(ApiError::conflict("not_mounted"));
    }
    Ok(())
}

/// Puts `replacement`, a part of the same type from stock, in the place of
/// `id`, which comes off and with `retire` is retired.
pub async fn replace(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    replacement: Uuid,
    at: OffsetDateTime,
    retire: bool,
) -> Result<(), ApiError> {
    let (old_type, _) = lock_component(&mut *db, user_id, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if replacement == id {
        return Err(ApiError::invalid("unknown_replacement"));
    }
    let (new_type, _) = lock_component(&mut *db, user_id, replacement)
        .await?
        .ok_or(ApiError::invalid("unknown_replacement"))?;
    if old_type != new_type {
        return Err(ApiError::invalid("type_mismatch"));
    }
    let place = open_mount(&mut *db, id)
        .await?
        .ok_or(ApiError::conflict("not_mounted"))?;
    if open_mount(&mut *db, replacement).await?.is_some() {
        return Err(ApiError::conflict("already_mounted"));
    }

    close(&mut *db, id, at).await?;
    insert(
        &mut *db,
        user_id,
        Planned {
            child: replacement,
            parent: place.parent_id,
            slot: place.slot,
            from: at,
            until: None,
        },
    )
    .await?;
    if retire {
        sqlx::query("UPDATE component SET retired_at = $2 WHERE id = $1")
            .bind(id)
            .bind(at)
            .execute(&mut *db)
            .await?;
        close_all(&mut *db, id, at).await?;
    }
    Ok(())
}

/// Unmounts everything that hangs on a bike or component of the user, at
/// any depth. Returns the parts that came off.
pub async fn disassemble(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    at: OffsetDateTime,
) -> Result<Vec<Uuid>, ApiError> {
    lock_component(&mut *db, user_id, id)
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
    .fetch_all(&mut *db)
    .await?;
    for part in &parts {
        close(&mut *db, *part, at).await?;
    }
    Ok(parts)
}
