//! Retiring a bike, with or without its parts, and bringing it back.

use serde::Deserialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::store;
use crate::{components::mounts::store as mounts, error::ApiError};

/// What happens to the parts of a bike that is retired.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum PartsGoTo {
    /// They come off and can go on another bike. What hangs on them (a tire
    /// on its wheel) stays there.
    Stock,
    /// They are retired with the bike, e.g. because it was sold.
    Retired,
}

/// Locks the bike and returns when it was retired; `404` if the user has no
/// such bike.
async fn lock(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<OffsetDateTime>, ApiError> {
    sqlx::query_scalar(
        "SELECT retired_at FROM component
         WHERE id = $1 AND user_id = $2 AND type = 'bike' FOR UPDATE",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(ApiError::not_found)
}

/// Retires the bike at `at`. It stops being the default bike, so new rides
/// do not go to it.
pub(super) async fn retire(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    at: OffsetDateTime,
    parts: PartsGoTo,
) -> Result<(), ApiError> {
    if lock(&mut *db, user_id, id).await?.is_some() {
        return Err(ApiError::conflict("already_retired"));
    }
    let mut retired = vec![id];
    match parts {
        PartsGoTo::Stock => mounts::close_all(&mut *db, id, at).await?,
        PartsGoTo::Retired => {
            retired.extend(mounts::disassemble(&mut *db, user_id, id, at).await?);
        }
    }
    sqlx::query("UPDATE component SET retired_at = $2 WHERE id = ANY ($1)")
        .bind(&retired)
        .bind(at)
        .execute(&mut *db)
        .await?;
    store::set_default(db, user_id, id, false).await
}

/// Undoes [`retire`]: the parts that came off with it go back on, except
/// those that were used elsewhere, retired on their own or replaced since.
/// The bike becomes the default again if there is none.
pub(super) async fn restore(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<(), ApiError> {
    let at = lock(&mut *db, user_id, id)
        .await?
        .ok_or(ApiError::conflict("not_retired"))?;
    // The mounts that ended at that moment, from the bike down. One that a
    // later mount of the part or in its slot would overlap stays closed.
    let (mounts, mut back): (Vec<Uuid>, Vec<Uuid>) = sqlx::query_as::<_, (Uuid, Uuid)>(
        "WITH RECURSIVE ended AS (
             SELECT m.id, m.child_id, m.parent_id FROM mount m
             JOIN component c ON c.id = m.child_id
             WHERE m.user_id = $1 AND m.unmounted_at = $3
               AND (c.retired_at IS NULL OR c.retired_at = $3)
               AND NOT EXISTS (
                   SELECT 1 FROM mount later
                   WHERE (later.child_id = m.child_id
                          OR (later.parent_id = m.parent_id AND later.slot = m.slot))
                     AND (later.unmounted_at IS NULL OR later.unmounted_at > $3)
               )
         ), back AS (
             SELECT id, child_id FROM ended WHERE parent_id = $2
           UNION
             SELECT e.id, e.child_id FROM ended e JOIN back b ON e.parent_id = b.child_id
         )
         SELECT id, child_id FROM back",
    )
    .bind(user_id)
    .bind(id)
    .bind(at)
    .fetch_all(&mut *db)
    .await?
    .into_iter()
    .unzip();
    back.push(id);
    sqlx::query("UPDATE component SET retired_at = NULL WHERE id = ANY ($1)")
        .bind(&back)
        .execute(&mut *db)
        .await?;
    sqlx::query("UPDATE mount SET unmounted_at = NULL WHERE id = ANY ($1)")
        .bind(&mounts)
        .execute(&mut *db)
        .await?;
    if store::default_bike(&mut *db, user_id).await?.is_none() {
        store::set_default(db, user_id, id, true).await?;
    }
    Ok(())
}
