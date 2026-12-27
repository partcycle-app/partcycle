//! Login codes, sessions and accounts in the database.

use std::net::IpAddr;

use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    CODE_TTL_MINUTES, MAX_CODE_ATTEMPTS, MAX_CODES_PER_ADDRESS, MAX_CODES_PER_CLIENT,
    MAX_CODES_PER_HOUR, MAX_CODES_TOTAL, SESSION_SEEN_EVERY_MINUTES, SESSION_TTL_DAYS,
    user::{UnitSystem, User},
};

/// Checks the limits for a new login code, `Err` with the seconds until one is
/// free again. Holds off other requests until the transaction ends, so that
/// parallel ones are counted too.
pub(super) async fn check_limits(
    db: &mut PgConnection,
    email: &str,
    client: Option<IpAddr>,
) -> sqlx::Result<Result<(), u64>> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('login_code', 0))")
        .execute(&mut *db)
        .await?;
    // A limit is free again when its oldest code is an hour old.
    let wait: Option<i64> = sqlx::query_scalar(
        "WITH recent AS (
             SELECT created_at,
                    lower(email) = lower($1)                   AS same_email,
                    client IS NOT DISTINCT FROM $2::text::inet AS same_client
             FROM login_code
             WHERE created_at > now() - interval '1 hour'
         ), used AS (
             SELECT count(*) AS n, min(created_at) AS oldest, $3 AS max
             FROM recent WHERE same_email AND same_client
           UNION ALL
             SELECT count(*), min(created_at), $4 FROM recent WHERE same_email
           UNION ALL
             SELECT count(*), min(created_at), $5 FROM recent
             WHERE same_client AND $2 IS NOT NULL
           UNION ALL
             SELECT count(*), min(created_at), $6 FROM recent
         )
         SELECT max(ceil(extract(epoch FROM oldest + interval '1 hour' - now())))::bigint
         FROM used WHERE n >= max",
    )
    .bind(email)
    .bind(client.map(|ip| ip.to_string()))
    .bind(MAX_CODES_PER_HOUR)
    .bind(MAX_CODES_PER_ADDRESS)
    .bind(MAX_CODES_PER_CLIENT)
    .bind(MAX_CODES_TOTAL)
    .fetch_one(db)
    .await?;
    Ok(wait.map_or(Ok(()), |secs| Err(secs.max(1).unsigned_abs())))
}

/// Stores the hash of a new login code; returns when it expires.
pub(super) async fn create_code(
    db: &mut PgConnection,
    id: Uuid,
    email: &str,
    hash: &[u8],
    client: Option<IpAddr>,
) -> sqlx::Result<OffsetDateTime> {
    sqlx::query_scalar(
        "INSERT INTO login_code (id, email, code_hash, expires_at, client)
         VALUES ($1, $2, $3, now() + make_interval(mins => $4), $5::text::inet)
         RETURNING expires_at",
    )
    .bind(id)
    .bind(email)
    .bind(hash)
    .bind(CODE_TTL_MINUTES)
    .bind(client.map(|ip| ip.to_string()))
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

/// The session (id and user) with this token, if it has not expired. Its use
/// pushes the end out to a full lifetime again; noted only every few minutes,
/// so that most requests write nothing.
pub(super) async fn use_session(
    db: &PgPool,
    token_hash: &[u8],
) -> sqlx::Result<Option<(Uuid, Uuid)>> {
    sqlx::query_as(
        "WITH found AS (
             SELECT id, user_id, last_seen_at FROM session
             WHERE token_hash = $1 AND expires_at > now()
         ), seen AS (
             UPDATE session
             SET last_seen_at = now(),
                 expires_at = greatest(expires_at, now() + make_interval(days => $2))
             WHERE id = (SELECT id FROM found
                         WHERE last_seen_at < now() - make_interval(mins => $3))
         )
         SELECT id, user_id FROM found",
    )
    .bind(token_hash)
    .bind(SESSION_TTL_DAYS)
    .bind(SESSION_SEEN_EVERY_MINUTES)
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

/// Ends all sessions of the user.
pub(super) async fn delete_sessions(db: &PgPool, user_id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM session WHERE user_id = $1")
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Deletes the user with everything that belongs to them, and the login codes
/// of their address.
pub(crate) async fn delete_user(db: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    let email: Option<String> =
        sqlx::query_scalar("DELETE FROM app_user WHERE id = $1 RETURNING email")
            .bind(id)
            .fetch_optional(&mut *db)
            .await?;
    // `None`: deleted at the same time on another device.
    if let Some(email) = email {
        sqlx::query("DELETE FROM login_code WHERE lower(email) = lower($1)")
            .bind(email)
            .execute(db)
            .await?;
    }
    Ok(())
}

/// Deletes login codes of the day before, which no limit counts any more;
/// returns how many.
pub(crate) async fn delete_old_codes(db: &PgPool) -> sqlx::Result<u64> {
    let deleted = sqlx::query("DELETE FROM login_code WHERE created_at < now() - interval '1 day'")
        .execute(db)
        .await?;
    Ok(deleted.rows_affected())
}

/// Deletes sessions that ran out; returns how many.
pub(crate) async fn delete_expired_sessions(db: &PgPool) -> sqlx::Result<u64> {
    let deleted = sqlx::query("DELETE FROM session WHERE expires_at <= now()")
        .execute(db)
        .await?;
    Ok(deleted.rows_affected())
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
