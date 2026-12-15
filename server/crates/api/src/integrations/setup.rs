//! After linking: mapping the provider's bikes to ours, and syncing.

use std::collections::{HashMap, HashSet};

use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use sqlx::{AssertSqlSafe, PgConnection, types::Json as SqlJson};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    Connection, ProviderPath, load_connection,
    sync::{self, IntegrationSync, RemoteBike},
};
use crate::{
    AppState, activities,
    auth::CurrentUser,
    components::{Fields, NewFields},
    error::{ApiError, JsonBody, Problem},
    fields::{Day, MAX_NAME_LEN},
};

/// What to do with the rides of one of the provider's bikes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum MappingAction {
    /// Put them on the existing bike `bike_id`.
    Assign,
    /// Create a bike named like the provider's and put them on it.
    Create,
    /// Leave them without a bike.
    Unassigned,
}

#[derive(Debug, Deserialize, ToSchema)]
pub(super) struct GearMapping {
    /// `id` of a bike in the connection's `gear`.
    gear_id: String,
    action: MappingAction,
    /// With `assign`: the app bike.
    #[serde(default)]
    bike_id: Option<Uuid>,
    /// With `create`: create the bike retired (for bikes that are gone).
    #[serde(default)]
    retired: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub(super) struct Setup {
    /// The provider's bikes not listed keep their current mapping (none at
    /// first: their rides stay unassigned).
    bikes: Vec<GearMapping>,
    /// Bike for rides without gear at the provider; `null`: unassigned.
    #[serde(default)]
    without_gear: Option<Uuid>,
    /// First day to import; absent or `null`: everything the provider has.
    #[serde(default)]
    history_from: Option<Day>,
}

/// Map the provider's bikes and start importing.
///
/// Can be sent again any time, e.g. for a new bike: rides from the provider
/// that sit where the old mapping put them (or nowhere) move along; rides
/// moved by hand stay. Each call queues a full sync from `history_from`.
#[utoipa::path(
    post,
    path = "/integrations/{provider}/setup",
    tag = "integrations",
    params(("provider" = super::Provider, Path, description = "The provider")),
    request_body = Setup,
    responses(
        (status = 202, description = "Saved; the sync runs in the background", body = Connection),
        (status = 404, description = "`not_found`: unknown provider or no account linked", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`unknown_gear`, `duplicate_gear`, `unknown_bike`, or `invalid_body` (e.g. `assign` without `bike_id`)", body = Problem, content_type = "application/problem+json"),
    ),
)]
pub(super) async fn setup_integration(
    State(state): State<AppState>,
    auth: CurrentUser,
    ProviderPath(provider): ProviderPath,
    JsonBody(req): JsonBody<Setup>,
) -> Result<(StatusCode, Json<Connection>), ApiError> {
    let user_id = auth.user_id;
    let source = provider.source().as_str();
    // A fixed column name per provider, never user input.
    let column = provider.gear_column();
    let mut tx = state.db.begin().await?;
    activities::lock_user(&mut tx, user_id).await?;
    let current: Option<(SqlJson<Vec<RemoteBike>>, Option<Uuid>)> = sqlx::query_as(
        "SELECT gear, without_gear_bike_id FROM integration
         WHERE user_id = $1 AND provider = $2 FOR UPDATE",
    )
    .bind(user_id)
    .bind(provider.as_str())
    .fetch_optional(&mut *tx)
    .await?;
    let (SqlJson(gear), old_without_gear) = current.ok_or_else(ApiError::not_found)?;

    let known: HashMap<&str, &RemoteBike> = gear.iter().map(|g| (g.id.as_str(), g)).collect();
    let mut seen = HashSet::new();
    for m in &req.bikes {
        if !known.contains_key(m.gear_id.as_str()) {
            return Err(ApiError::invalid("unknown_gear"));
        }
        if !seen.insert(m.gear_id.as_str()) {
            return Err(ApiError::invalid("duplicate_gear"));
        }
        match (m.action, m.bike_id) {
            (MappingAction::Assign, None) => return Err(ApiError::invalid("invalid_body")),
            (MappingAction::Assign, bike) => activities::check_bike(&mut tx, user_id, bike).await?,
            (_, Some(_)) => return Err(ApiError::invalid("invalid_body")),
            _ => {}
        }
    }
    activities::check_bike(&mut tx, user_id, req.without_gear).await?;

    let old = sync::gear_mapping(&mut tx, provider, user_id).await?;
    for m in &req.bikes {
        let bike_id = match m.action {
            MappingAction::Unassigned => None,
            MappingAction::Assign => m.bike_id,
            MappingAction::Create => {
                Some(create_bike(&mut tx, user_id, known[m.gear_id.as_str()], m.retired).await?)
            }
        };
        // One gear per bike and one bike per gear.
        sqlx::query(AssertSqlSafe(format!(
            "UPDATE bike_profile bp SET {column} = NULL
             FROM component c
             WHERE c.id = bp.component_id AND c.user_id = $1
               AND (bp.{column} = $2 OR c.id = $3)"
        )))
        .bind(user_id)
        .bind(&m.gear_id)
        .bind(bike_id)
        .execute(&mut *tx)
        .await?;
        if let Some(bike) = bike_id {
            sqlx::query(AssertSqlSafe(format!(
                "INSERT INTO bike_profile (component_id, {column}) VALUES ($1, $2)
                 ON CONFLICT (component_id) DO UPDATE SET {column} = EXCLUDED.{column}"
            )))
            .bind(bike)
            .bind(&m.gear_id)
            .execute(&mut *tx)
            .await?;
        }
        // Rides still where the old mapping put them follow the new one.
        sqlx::query(
            "UPDATE activity SET bike_id = $5
             WHERE user_id = $1 AND source = $2 AND source_gear_id = $3
               AND (bike_id IS NULL OR bike_id IS NOT DISTINCT FROM $4)",
        )
        .bind(user_id)
        .bind(source)
        .bind(&m.gear_id)
        .bind(old.get(&m.gear_id).copied())
        .bind(bike_id)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE activity SET bike_id = $4
         WHERE user_id = $1 AND source = $2 AND source_gear_id IS NULL
           AND (bike_id IS NULL OR bike_id IS NOT DISTINCT FROM $3)",
    )
    .bind(user_id)
    .bind(source)
    .bind(old_without_gear)
    .bind(req.without_gear)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE integration
         SET status = 'active', history_from = $3, without_gear_bike_id = $4
         WHERE user_id = $1 AND provider = $2",
    )
    .bind(user_id)
    .bind(provider.as_str())
    .bind(req.history_from.map(|d| d.0))
    .bind(req.without_gear)
    .execute(&mut *tx)
    .await?;
    state
        .jobs
        .insert(IntegrationSync {
            provider,
            user_id,
            full: true,
        })
        .tx(&mut tx)
        .await
        .map_err(|err| ApiError::Internal(anyhow::anyhow!(err)))?;
    let connection = load_connection(&mut tx, provider, user_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("connection vanished"))?;
    tx.commit().await?;
    Ok((StatusCode::ACCEPTED, Json(connection)))
}

/// Creates a bike named like the provider's, with a bike profile.
async fn create_bike(
    db: &mut PgConnection,
    user_id: Uuid,
    gear: &RemoteBike,
    retired: bool,
) -> Result<Uuid, ApiError> {
    let name = gear
        .name
        .as_deref()
        .map(|n| n.trim().chars().take(MAX_NAME_LEN).collect::<String>())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Bike".to_owned());
    let fields = Fields::from_new(NewFields {
        name,
        brand: None,
        model: None,
        purchased_at: None,
        price: None,
        initial_distance: 0,
        initial_moving_time: 0,
        notes: None,
    })?;
    let id = fields.insert(&mut *db, user_id, "bike", None).await?;
    if retired {
        sqlx::query("UPDATE component SET retired_at = now() WHERE id = $1")
            .bind(id)
            .execute(&mut *db)
            .await?;
    }
    sqlx::query("INSERT INTO bike_profile (component_id, is_default) VALUES ($1, false)")
        .bind(id)
        .execute(&mut *db)
        .await?;
    Ok(id)
}

/// Sync now, e.g. after recording a ride. Reads the last few days.
#[utoipa::path(
    post,
    path = "/integrations/{provider}/sync",
    tag = "integrations",
    params(("provider" = super::Provider, Path, description = "The provider")),
    responses(
        (status = 202, description = "Queued (or already waiting)"),
        (status = 404, description = "`not_found`: unknown provider or no account linked", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`setup_required`: map the gear first", body = Problem, content_type = "application/problem+json"),
    ),
)]
pub(super) async fn request_sync(
    State(state): State<AppState>,
    auth: CurrentUser,
    ProviderPath(provider): ProviderPath,
) -> Result<StatusCode, ApiError> {
    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM integration WHERE user_id = $1 AND provider = $2")
            .bind(auth.user_id)
            .bind(provider.as_str())
            .fetch_optional(&state.db)
            .await?;
    match status.as_deref() {
        None => return Err(ApiError::not_found()),
        Some("active") => {}
        Some(_) => return Err(ApiError::conflict("setup_required")),
    }
    state
        .jobs
        .insert(IntegrationSync {
            provider,
            user_id: auth.user_id,
            full: false,
        })
        .await
        .map_err(|err| ApiError::Internal(anyhow::anyhow!(err)))?;
    Ok(StatusCode::ACCEPTED)
}
