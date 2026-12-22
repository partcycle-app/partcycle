//! Linked accounts in the database: the link, its credentials, gear and
//! sync state.

use std::collections::{HashMap, HashSet};

use domain::{activity::Provider, timestamp::Timestamp};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool, types::Json as SqlJson};
use time::{Date, Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use super::provider::{Account, Credentials, Linked, Method, RemoteBike};
use crate::{
    bikes::mapping,
    crypto::Cipher,
    error::ApiError,
    fields::{Day, saturating_i64},
};

/// A linked account.
#[derive(Debug, Serialize, ToSchema)]
pub struct Connection {
    pub provider: Provider,
    /// The account at the provider, e.g. Intervals' athlete id.
    #[schema(example = "i12345")]
    pub account_id: String,
    pub account_name: Option<String>,
    pub method: Method,
    /// Granted OAuth scopes; `null` for API keys.
    #[schema(example = "ACTIVITY:READ")]
    pub scope: Option<String>,
    pub connected_at: Timestamp,
    pub status: ConnectionStatus,
    /// First day imported; `null`: everything.
    pub history_from: Option<Day>,
    /// Bike for rides without gear at the provider; `null`: unassigned.
    pub without_gear_bike_id: Option<Uuid>,
    /// When the last sync that went through started.
    pub synced_at: Option<Timestamp>,
    /// Why syncing stopped: `unauthorized` (access revoked at the provider,
    /// link again). `null` while all is well.
    pub sync_error: Option<String>,
    /// Rides the provider has but does not pass on. Intervals: those it got
    /// from Strava; connect the device to Intervals directly, and import
    /// older ones from the Strava export.
    pub withheld_rides: i64,
    /// The account's bikes at the provider, for the mapping.
    pub gear: Vec<ProviderBike>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ConnectionStatus {
    /// Linked; map the gear with `POST /v1/integrations/{provider}/setup`
    /// to start importing.
    Setup,
    /// Rides are synced in the background.
    Active,
}

/// A bike as the provider knows it.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProviderBike {
    /// The provider's gear id, e.g. Intervals' `b12345`; refer to the bike
    /// by it in the setup.
    #[schema(example = "b12345")]
    pub key: String,
    pub name: Option<String>,
    pub retired: bool,
    /// Metres, as the provider counts them.
    pub distance: Option<i64>,
    /// The app bike its rides go to; `null`: not mapped (rides unassigned).
    pub bike_id: Option<Uuid>,
    /// When not mapped: an app bike with the same name.
    pub suggested_bike_id: Option<Uuid>,
    /// Rides with this gear that have no bike, e.g. because the gear was
    /// new. Mapping it moves them.
    pub unassigned_rides: i64,
}

#[derive(sqlx::FromRow)]
struct ConnectionRow {
    account_id: String,
    account_name: Option<String>,
    method: Method,
    scope: Option<String>,
    connected_at: time::OffsetDateTime,
    status: ConnectionStatus,
    history_from: Option<time::Date>,
    without_gear_bike_id: Option<Uuid>,
    synced_at: Option<time::OffsetDateTime>,
    sync_error: Option<String>,
    gear: SqlJson<Vec<RemoteBike>>,
    withheld_rides: i64,
}

impl ConnectionRow {
    fn into_connection(self, provider: Provider, gear: Vec<ProviderBike>) -> Connection {
        Connection {
            provider,
            account_id: self.account_id,
            account_name: self.account_name,
            method: self.method,
            scope: self.scope,
            connected_at: self.connected_at.into(),
            status: self.status,
            history_from: self.history_from.map(Day),
            without_gear_bike_id: self.without_gear_bike_id,
            synced_at: self.synced_at.map(Into::into),
            sync_error: self.sync_error,
            withheld_rides: self.withheld_rides,
            gear,
        }
    }
}

/// The user's account at `provider`, with its bikes; `None` if not linked.
pub(super) async fn load(
    db: &mut PgConnection,
    provider: Provider,
    user_id: Uuid,
) -> Result<Option<Connection>, ApiError> {
    let row: Option<ConnectionRow> = sqlx::query_as(
        "SELECT account_id, account_name, method, scope, connected_at, status, history_from,
                without_gear_bike_id, synced_at, sync_error, gear,
                (SELECT count(*) FROM integration_withheld w
                 WHERE w.user_id = i.user_id AND w.provider = i.provider) AS withheld_rides
         FROM integration i WHERE user_id = $1 AND provider = $2",
    )
    .bind(user_id)
    .bind(provider)
    .fetch_optional(&mut *db)
    .await?;
    let Some(row) = row else { return Ok(None) };

    let mapping = mapping::by_gear(&mut *db, user_id, provider.source()).await?;
    let names: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, lower(name) FROM component WHERE user_id = $1 AND type = 'bike' ORDER BY id",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let unassigned: HashMap<String, i64> = sqlx::query_as(
        "SELECT source_gear_id, count(*) FROM activity
         WHERE user_id = $1 AND source = $2 AND source_gear_id IS NOT NULL
           AND bike_id IS NULL
         GROUP BY source_gear_id",
    )
    .bind(user_id)
    .bind(provider.source())
    .fetch_all(&mut *db)
    .await?
    .into_iter()
    .collect();
    let gear = row
        .gear
        .0
        .iter()
        .map(|g| {
            let bike_id = mapping.get(&g.id).copied();
            let suggested_bike_id = bike_id.is_none().then(|| {
                let name = g.name.as_deref()?.trim().to_lowercase();
                names.iter().find(|(_, n)| *n == name).map(|(id, _)| *id)
            });
            ProviderBike {
                key: g.id.clone(),
                name: g.name.clone(),
                retired: g.retired,
                distance: g.distance.map(|d| saturating_i64(d.round())),
                bike_id,
                suggested_bike_id: suggested_bike_id.flatten(),
                unassigned_rides: unassigned.get(&g.id).copied().unwrap_or(0),
            }
        })
        .collect();
    Ok(Some(row.into_connection(provider, gear)))
}

/// The stored credentials of `user_id` at `provider`, if linked.
pub(super) async fn credentials(
    db: &mut PgConnection,
    cipher: &Cipher,
    provider: Provider,
    user_id: Uuid,
) -> anyhow::Result<Option<Linked>> {
    let row: Option<(String, Method, Vec<u8>)> = sqlx::query_as(
        "SELECT account_id, method, secret FROM integration
         WHERE user_id = $1 AND provider = $2",
    )
    .bind(user_id)
    .bind(provider)
    .fetch_optional(db)
    .await?;
    let Some((account_id, method, secret)) = row else {
        return Ok(None);
    };
    let secret = String::from_utf8(cipher.open(&secret, user_id.as_bytes())?)?;
    let credentials = match method {
        Method::ApiKey => Credentials::ApiKey(secret),
        Method::Oauth => Credentials::Token(secret),
    };
    Ok(Some(Linked {
        account_id,
        method,
        credentials,
    }))
}

/// Remembers an OAuth flow until the provider sends the user back; drops
/// expired ones. Returns when it expires.
pub(super) async fn start_authorization(
    db: &mut PgConnection,
    provider: Provider,
    user_id: Uuid,
    state: &str,
    verifier: &str,
) -> Result<OffsetDateTime, sqlx::Error> {
    sqlx::query("DELETE FROM integration_authorization WHERE expires_at < now()")
        .execute(&mut *db)
        .await?;
    sqlx::query_scalar(
        "INSERT INTO integration_authorization (state, user_id, provider, code_verifier)
         VALUES ($1, $2, $3, $4) RETURNING expires_at",
    )
    .bind(state)
    .bind(user_id)
    .bind(provider)
    .bind(verifier)
    .fetch_one(db)
    .await
}

/// Ends the OAuth flow `state` of the user and returns its PKCE verifier;
/// `None` if there is no such flow (any more).
pub(super) async fn take_authorization(
    db: &PgPool,
    provider: Provider,
    user_id: Uuid,
    state: &str,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "DELETE FROM integration_authorization
         WHERE state = $1 AND user_id = $2 AND provider = $3 AND expires_at > now()
         RETURNING code_verifier",
    )
    .bind(state)
    .bind(user_id)
    .bind(provider)
    .fetch_optional(db)
    .await
}

/// Links the account, replacing the user's link to this provider.
/// `409 account_already_linked` if another user has it.
pub(super) async fn save(
    db: &mut PgConnection,
    provider: Provider,
    user_id: Uuid,
    account: &Account,
    method: Method,
    sealed: &[u8],
    scope: Option<&str>,
) -> Result<(), ApiError> {
    let taken: Option<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM integration
         WHERE provider = $1 AND account_id = $2 AND user_id <> $3",
    )
    .bind(provider)
    .bind(&account.id)
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?;
    if taken.is_some() {
        return Err(ApiError::conflict("account_already_linked"));
    }
    sqlx::query(
        "INSERT INTO integration (user_id, provider, account_id, account_name, method, secret, scope)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (user_id, provider) DO UPDATE
         SET account_id = EXCLUDED.account_id, account_name = EXCLUDED.account_name,
             method = EXCLUDED.method, secret = EXCLUDED.secret, scope = EXCLUDED.scope,
             connected_at = now(), sync_error = NULL,
             -- Another account: its gear and rides need a new setup.
             status = CASE WHEN integration.account_id = EXCLUDED.account_id
                           THEN integration.status ELSE 'setup' END,
             synced_at = CASE WHEN integration.account_id = EXCLUDED.account_id
                              THEN integration.synced_at END",
    )
    .bind(user_id)
    .bind(provider)
    .bind(&account.id)
    .bind(&account.name)
    .bind(method)
    .bind(sealed)
    .bind(scope)
    .execute(&mut *db)
    .await
    .map_err(|err| match &err {
        // Another user linked the same account in the meantime.
        sqlx::Error::Database(e) if e.is_unique_violation() => {
            ApiError::conflict("account_already_linked")
        }
        _ => err.into(),
    })?;
    Ok(())
}

/// Unlinks the account; `false` if there is none.
pub(super) async fn delete(
    db: &PgPool,
    provider: Provider,
    user_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let deleted = sqlx::query("DELETE FROM integration WHERE user_id = $1 AND provider = $2")
        .bind(user_id)
        .bind(provider)
        .execute(db)
        .await?
        .rows_affected();
    Ok(deleted > 0)
}

/// Keeps the account's bikes for the mapping screen.
pub(super) async fn set_gear(
    db: &PgPool,
    provider: Provider,
    user_id: Uuid,
    gear: &[RemoteBike],
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE integration SET gear = $3 WHERE user_id = $1 AND provider = $2")
        .bind(user_id)
        .bind(provider)
        .bind(SqlJson(gear))
        .execute(db)
        .await?;
    Ok(())
}

/// The account's bikes and the bike for rides without gear, locked until the
/// transaction ends; `None` if not linked.
pub(super) async fn lock_mapping(
    db: &mut PgConnection,
    provider: Provider,
    user_id: Uuid,
) -> Result<Option<(Vec<RemoteBike>, Option<Uuid>)>, sqlx::Error> {
    let row: Option<(SqlJson<Vec<RemoteBike>>, Option<Uuid>)> = sqlx::query_as(
        "SELECT gear, without_gear_bike_id FROM integration
         WHERE user_id = $1 AND provider = $2 FOR UPDATE",
    )
    .bind(user_id)
    .bind(provider)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|(SqlJson(gear), without_gear)| (gear, without_gear)))
}

/// Moves the provider's rides with this gear (`None`: without gear) that are
/// still on bike `from`, or on none, to bike `to`.
pub(super) async fn move_rides(
    db: &mut PgConnection,
    provider: Provider,
    user_id: Uuid,
    gear_id: Option<&str>,
    from: Option<Uuid>,
    to: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE activity SET bike_id = $5
         WHERE user_id = $1 AND source = $2 AND source_gear_id IS NOT DISTINCT FROM $3
           AND (bike_id IS NULL OR bike_id IS NOT DISTINCT FROM $4)",
    )
    .bind(user_id)
    .bind(provider.source())
    .bind(gear_id)
    .bind(from)
    .bind(to)
    .execute(db)
    .await?;
    Ok(())
}

/// The gear is mapped: rides are synced from now on.
pub(super) async fn activate(
    db: &mut PgConnection,
    provider: Provider,
    user_id: Uuid,
    history_from: Option<Date>,
    without_gear: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE integration
         SET status = 'active', history_from = $3, without_gear_bike_id = $4
         WHERE user_id = $1 AND provider = $2",
    )
    .bind(user_id)
    .bind(provider)
    .bind(history_from)
    .bind(without_gear)
    .execute(db)
    .await?;
    Ok(())
}

/// Whether the link is set up; `None` if not linked.
pub(super) async fn status(
    db: &PgPool,
    provider: Provider,
    user_id: Uuid,
) -> Result<Option<ConnectionStatus>, sqlx::Error> {
    sqlx::query_scalar("SELECT status FROM integration WHERE user_id = $1 AND provider = $2")
        .bind(user_id)
        .bind(provider)
        .fetch_optional(db)
        .await
}

/// The users whose links to these accounts are being synced.
pub(super) async fn active_users(
    db: &PgPool,
    provider: Provider,
    accounts: &[String],
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT user_id FROM integration
         WHERE provider = $1 AND account_id = ANY ($2)
           AND status = 'active' AND sync_error IS NULL",
    )
    .bind(provider)
    .bind(accounts)
    .fetch_all(db)
    .await
}

/// The links not synced within `every`.
pub(super) async fn due(
    db: &PgPool,
    every: Duration,
) -> Result<Vec<(Provider, Uuid)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT provider, user_id FROM integration
         WHERE status = 'active' AND sync_error IS NULL
           AND (synced_at IS NULL OR synced_at < now() - $1::interval)",
    )
    .bind(format!("{} seconds", every.whole_seconds()))
    .fetch_all(db)
    .await
}

/// What a sync goes by.
#[derive(Debug, sqlx::FromRow)]
pub(super) struct SyncState {
    pub(super) status: ConnectionStatus,
    pub(super) history_from: Option<Date>,
    #[sqlx(rename = "without_gear_bike_id")]
    pub(super) without_gear: Option<Uuid>,
    pub(super) synced_at: Option<OffsetDateTime>,
}

pub(super) async fn sync_state(
    db: &mut PgConnection,
    provider: Provider,
    user_id: Uuid,
) -> Result<SyncState, sqlx::Error> {
    sqlx::query_as(
        "SELECT status, history_from, without_gear_bike_id, synced_at
         FROM integration WHERE user_id = $1 AND provider = $2",
    )
    .bind(user_id)
    .bind(provider)
    .fetch_one(db)
    .await
}

/// A sync that began at `started` went through.
pub(super) async fn synced(
    db: &mut PgConnection,
    provider: Provider,
    user_id: Uuid,
    started: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE integration SET synced_at = $3, sync_error = NULL
         WHERE user_id = $1 AND provider = $2",
    )
    .bind(user_id)
    .bind(provider)
    .bind(started)
    .execute(db)
    .await?;
    Ok(())
}

/// The provider refuses our access: syncing stops until the user links again.
pub(super) async fn set_unauthorized(
    db: &PgPool,
    provider: Provider,
    user_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE integration SET sync_error = 'unauthorized'
         WHERE user_id = $1 AND provider = $2",
    )
    .bind(user_id)
    .bind(provider)
    .execute(db)
    .await?;
    Ok(())
}

/// The provider's ids of rides the user deleted here; they stay away.
pub(super) async fn dismissed(
    db: &mut PgConnection,
    provider: Provider,
    user_id: Uuid,
) -> Result<HashSet<String>, sqlx::Error> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT external_id FROM integration_dismissed WHERE user_id = $1 AND provider = $2",
    )
    .bind(user_id)
    .bind(provider)
    .fetch_all(db)
    .await?;
    Ok(ids.into_iter().collect())
}

/// Notes a ride the provider has but does not pass on.
pub(super) async fn withhold(
    db: &mut PgConnection,
    provider: Provider,
    user_id: Uuid,
    external_id: &str,
    origin: Option<&str>,
    started_on: Option<Date>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO integration_withheld
             (user_id, provider, external_id, origin, started_on)
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
    )
    .bind(user_id)
    .bind(provider)
    .bind(external_id)
    .bind(origin)
    .bind(started_on)
    .execute(db)
    .await?;
    Ok(())
}
