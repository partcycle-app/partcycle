//! Recording and deleting dry notes in the database.

use domain::{error::Violation, service::ServiceKind};
use sqlx::{PgConnection, PgExecutor};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    error::ApiError,
    maintenance::rules::store::{self as rules, ServiceRule},
};

/// Notes that the chain of the rule `id` sounds dry, and returns the rule.
pub async fn create(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<ServiceRule, ApiError> {
    let row = rules::load_locked(&mut *db, user_id, id).await?;
    if row.kind != ServiceKind::Wax {
        return Err(ApiError::violation(Violation::KindNotAllowed));
    }
    let now = OffsetDateTime::now_utc();
    if row.counted_from > now {
        return Err(ApiError::conflict("rule_not_started"));
    }
    if row.dry_note_id.is_some() {
        return Err(ApiError::conflict("already_noted"));
    }
    sqlx::query(
        "INSERT INTO dry_note (component_id, kind, noted_at, used_distance, used_moving_time)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(row.component_id)
    .bind(row.kind)
    .bind(now)
    .bind(row.distance)
    .bind(row.moving_time)
    .execute(&mut *db)
    .await?;
    rules::load_one(db, user_id, id).await
}

/// Deletes a note of the user; `404` if there is none.
pub async fn delete(db: impl PgExecutor<'_>, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let deleted = sqlx::query(
        "DELETE FROM dry_note n USING component c
         WHERE n.id = $1 AND c.id = n.component_id AND c.user_id = $2",
    )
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
