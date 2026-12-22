//! Login codes, sessions and accounts in the database.

use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    CODE_TTL_MINUTES, MAX_CODE_ATTEMPTS, SESSION_TTL_DAYS,
    user::{UnitSystem, User},
};

/// How many codes the address requested within the last hour, and the
/// seconds until the oldest of them drops out of that window.
pub(super) async fn recent_codes(db: &PgPool, email: &str) -> sqlx::Result<(i64, Option<i64>)> {
    sqlx::query_as(
        "SELECT count(*),
                ceil(extract(epoch FROM min(created_at) + interval '1 hour' - now()))::bigint
         FROM login_code
         WHERE lower(email) = lower($1) AND created_at > now() - interval '1 hour'",
    )
    .bind(email)
    .fetch_one(db)
    .await
}

/// Stores the hash of a new login code; returns when it expires.
pub(super) async fn create_code(
    db: &PgPool,
    id: Uuid,
    email: &str,
    hash: &[u8],
) -> sqlx::Result<OffsetDateTime> {
    sqlx::query_scalar(
        "INSERT INTO login_code (id, email, code_hash, expires_at)
         VALUES ($1, $2, $3, now() + make_interval(mins => $4))
         RETURNING expires_at",
    )
    .bind(id)
    .bind(email)
    .bind(hash)
    .bind(CODE_TTL_MINUTES)
    .fetch_one(db)
    .await
}

/// Counts an attempt at a login code and returns its address and hash;
/// `None` if it is used, expired or out of attempts.
pub(super) async fn try_code(
    db: &mut PgConnection,
    id: Uuid,
) -> sqlx::Result<Option<(String, Vec<u8>)>> {
    sqlx::query_as(
        "UPDATE login_code SET attempts = attempts + 1
         WHERE id = $1 AND consumed_at IS NULL AND expires_at > now() AND attempts < $2
         RETURNING email, code_hash",
    )
    .bind(id)
    .bind(MAX_CODE_ATTEMPTS)
    .fetch_optional(db)
    .await
}

/// The code was used; it does not work again.
pub(super) async fn consume_code(db: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE login_code SET consumed_at = now() WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// The account of the address, created with `unit_system` on first login.
pub(super) async fn find_or_create_user(
    db: &mut PgConnection,
    email: &str,
    unit_system: UnitSystem,
) -> sqlx::Result<User> {
    sqlx::query_as(
        "INSERT INTO app_user (email, unit_system) VALUES ($1, $2)
         ON CONFLICT ((lower(email))) DO UPDATE SET email = app_user.email
         RETURNING id, email, unit_system",
    )
    .bind(email)
    .bind(unit_system)
    .fetch_one(db)
    .await
}

/// Starts a session; returns its id and when it expires.
pub(super) async fn create_session(
    db: &mut PgConnection,
    user_id: Uuid,
    token_hash: &[u8],
    user_agent: Option<&str>,
) -> sqlx::Result<(Uuid, OffsetDateTime)> {
    sqlx::query_as(
        "INSERT INTO session (user_id, token_hash, user_agent, expires_at)
         VALUES ($1, $2, $3, now() + make_interval(days => $4))
         RETURNING id, expires_at",
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(user_agent)
    .bind(SESSION_TTL_DAYS)
    .fetch_one(db)
    .await
}

/// The session (id and user) with this token, if it has not expired.
/// Every use pushes the end out to a full lifetime again.
pub(super) async fn use_session(
    db: &PgPool,
    token_hash: &[u8],
) -> sqlx::Result<Option<(Uuid, Uuid)>> {
    sqlx::query_as(
        "UPDATE session
         SET last_seen_at = now(),
             expires_at = greatest(expires_at, now() + make_interval(days => $2))
         WHERE token_hash = $1 AND expires_at > now()
         RETURNING id, user_id",
    )
    .bind(token_hash)
    .bind(SESSION_TTL_DAYS)
    .fetch_optional(db)
    .await
}

pub(super) async fn delete_session(db: &PgPool, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM session WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub(super) async fn user(db: &PgPool, id: Uuid) -> sqlx::Result<User> {
    sqlx::query_as("SELECT id, email, unit_system FROM app_user WHERE id = $1")
        .bind(id)
        .fetch_one(db)
        .await
}

/// Changes the user's settings; `None` keeps the unit system.
pub(super) async fn update_user(
    db: &PgPool,
    id: Uuid,
    unit_system: Option<UnitSystem>,
) -> sqlx::Result<User> {
    sqlx::query_as(
        "UPDATE app_user SET unit_system = coalesce($2, unit_system)
         WHERE id = $1
         RETURNING id, email, unit_system",
    )
    .bind(id)
    .bind(unit_system)
    .fetch_one(db)
    .await
}
