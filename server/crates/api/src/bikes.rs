//! Bikes: components of type `bike`, the roots of the mount tree.
//!
//! Activities are assigned to bikes. A bike's detail response carries the
//! tree of currently mounted components with their usage, so a bike screen
//! needs a single call.

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
// Dynamic SQL below only splices in constant fragments; values are bound.
use sqlx::{AssertSqlSafe, PgConnection};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentUser,
    builds::{self, FromBuild},
    components::{
        ComponentNode, ComponentType, Fields, FieldsPatch, NewFields, Status, close_open_mounts,
        mounted_tree,
    },
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
    fields::{Day, Timestamp, nullable},
    pagination::{Page, PageParams},
    usage::{self, Usage},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_bikes, create_bike))
        .routes(routes!(get_bike, update_bike, delete_bike))
}

/// What kind of bike it is; clients draw the matching outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum BikeType {
    Road,
    Gravel,
    /// Mountain bike with front suspension only.
    Hardtail,
    /// Mountain bike with front and rear suspension.
    FullSuspension,
}

impl BikeType {
    pub const ALL: [Self; 4] = [
        Self::Road,
        Self::Gravel,
        Self::Hardtail,
        Self::FullSuspension,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Road => "road",
            Self::Gravel => "gravel",
            Self::Hardtail => "hardtail",
            Self::FullSuspension => "full_suspension",
        }
    }
}

/// A bike with its total usage.
#[derive(Debug, Serialize, ToSchema)]
pub struct Bike {
    pub id: Uuid,
    #[schema(example = "Gravel")]
    pub name: String,
    pub brand: Option<String>,
    pub model: Option<String>,
    pub purchased_at: Option<Day>,
    /// Decimal string, e.g. `"2499.00"`.
    pub price: Option<String>,
    /// Metres ridden before the first recorded activity.
    pub initial_distance: i64,
    /// Seconds ridden before the first recorded activity.
    pub initial_moving_time: i64,
    pub retired_at: Option<Timestamp>,
    pub notes: Option<String>,
    pub created_at: Timestamp,
    /// `null` until the user picks one, e.g. for bikes from the Strava import.
    pub bike_type: Option<BikeType>,
    /// New activities go to the default bike unless the client picks a bike
    /// or leaves them unassigned.
    pub is_default: bool,
    /// Total usage including the initial values.
    pub usage: Usage,
}

/// A bike with the tree of components currently mounted on it.
#[derive(Debug, Serialize, ToSchema)]
pub struct BikeDetail {
    #[serde(flatten)]
    pub bike: Bike,
    /// Components mounted directly on the bike, each with its own subtree.
    pub components: Vec<ComponentNode>,
}

#[derive(Debug, sqlx::FromRow)]
struct BikeRow {
    id: Uuid,
    name: String,
    brand: Option<String>,
    model: Option<String>,
    purchased_at: Option<Date>,
    price: Option<String>,
    initial_distance: i64,
    initial_moving_time: i64,
    retired_at: Option<OffsetDateTime>,
    notes: Option<String>,
    created_at: OffsetDateTime,
    bike_type: Option<BikeType>,
    is_default: bool,
}

impl BikeRow {
    fn into_bike(self, usage: Usage) -> Bike {
        Bike {
            id: self.id,
            name: self.name,
            brand: self.brand,
            model: self.model,
            purchased_at: self.purchased_at.map(Day),
            price: self.price,
            initial_distance: self.initial_distance,
            initial_moving_time: self.initial_moving_time,
            retired_at: self.retired_at.map(Timestamp),
            notes: self.notes,
            created_at: self.created_at.into(),
            bike_type: self.bike_type,
            is_default: self.is_default,
            usage,
        }
    }
}

const BIKE_SELECT: &str = "SELECT c.id, c.name, c.brand, c.model, c.purchased_at, \
     c.price::text AS price, c.initial_distance, c.initial_moving_time, c.retired_at, c.notes, \
     c.created_at, bp.bike_type, COALESCE(bp.is_default, false) AS is_default \
     FROM component c LEFT JOIN bike_profile bp ON bp.component_id = c.id \
     WHERE c.type = 'bike' AND c.user_id = $1";

async fn load_bike(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<BikeDetail, ApiError> {
    let row: BikeRow = sqlx::query_as(AssertSqlSafe(format!("{BIKE_SELECT} AND c.id = $2")))
        .bind(user_id)
        .bind(id)
        .fetch_optional(&mut *db)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let usage = usage::for_component(&mut *db, id)
        .await?
        .unwrap_or_default();
    let components = mounted_tree(db, user_id, id).await?;
    Ok(BikeDetail {
        bike: row.into_bike(usage),
        components,
    })
}

/// Makes `id` the only default bike of the user, or clears its flag.
async fn set_default(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    is_default: bool,
) -> Result<(), ApiError> {
    if is_default {
        sqlx::query(
            "UPDATE bike_profile bp SET is_default = false
             FROM component c
             WHERE c.id = bp.component_id AND c.user_id = $1 AND bp.component_id <> $2
               AND bp.is_default",
        )
        .bind(user_id)
        .bind(id)
        .execute(&mut *db)
        .await?;
    }
    sqlx::query(
        "INSERT INTO bike_profile (component_id, is_default) VALUES ($1, $2)
         ON CONFLICT (component_id) DO UPDATE SET is_default = EXCLUDED.is_default",
    )
    .bind(id)
    .bind(is_default)
    .execute(&mut *db)
    .await?;
    Ok(())
}

/// Sets or clears the bike type. Refused (`409 slot_in_use`) while a part
/// is mounted in a slot the new type does not have, e.g. a rear shock when
/// a full suspension bike becomes a hardtail.
async fn set_bike_type(
    db: &mut PgConnection,
    id: Uuid,
    bike_type: Option<BikeType>,
) -> Result<(), ApiError> {
    let in_use: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM mount m
             JOIN slot s ON s.parent_type = 'bike' AND s.key = m.slot
             WHERE m.parent_id = $1 AND m.unmounted_at IS NULL
               AND s.bike_types IS NOT NULL
               AND NOT COALESCE($2 = ANY (s.bike_types), false))",
    )
    .bind(id)
    .bind(bike_type)
    .fetch_one(&mut *db)
    .await?;
    if in_use {
        return Err(ApiError::conflict("slot_in_use"));
    }
    sqlx::query(
        "INSERT INTO bike_profile (component_id, bike_type) VALUES ($1, $2)
         ON CONFLICT (component_id) DO UPDATE SET bike_type = EXCLUDED.bike_type",
    )
    .bind(id)
    .bind(bike_type)
    .execute(&mut *db)
    .await?;
    Ok(())
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ListBikesParams {
    /// `active` (default), `retired` or `all`.
    #[serde(default)]
    #[param(inline)]
    status: Status,
}

/// List bikes.
#[utoipa::path(
    get,
    path = "/bikes",
    tag = "bikes",
    params(ListBikesParams, PageParams),
    responses(
        (status = 200, description = "Bikes in creation order", body = Page<Bike>),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_bikes(
    State(state): State<AppState>,
    auth: CurrentUser,
    QueryParams(filter): QueryParams<ListBikesParams>,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<Bike>>, ApiError> {
    let limit = page.limit()?;
    let after = page
        .cursor()?
        .map(|c| {
            c.parse::<Uuid>()
                .map_err(|_| ApiError::invalid("invalid_cursor"))
        })
        .transpose()?;

    let mut db = state.db.acquire().await?;
    let rows: Vec<BikeRow> = sqlx::query_as(AssertSqlSafe(format!(
        "{BIKE_SELECT} AND {} AND ($2::uuid IS NULL OR c.id > $2)
         ORDER BY c.id LIMIT $3",
        filter.status.condition()
    )))
    .bind(auth.user_id)
    .bind(after)
    .bind(i64::from(limit) + 1)
    .fetch_all(&mut *db)
    .await?;
    let usage = usage::for_user(&mut *db, auth.user_id).await?;

    let bikes = rows
        .into_iter()
        .map(|row| {
            let u = usage.get(&row.id).copied().unwrap_or_default();
            row.into_bike(u)
        })
        .collect();
    Ok(Json(Page::new(bikes, limit, |b| b.id.to_string())))
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateBike {
    #[serde(flatten)]
    fields: NewFields,
    /// Make this the default bike; any other default bike loses the flag.
    #[serde(default)]
    is_default: bool,
    /// Defaults to the build's type with `build`, which must match.
    #[serde(default)]
    bike_type: Option<BikeType>,
    /// Add the parts of a catalog build, mounted, and start its suggested
    /// service rules, all in the same step.
    #[serde(default)]
    build: Option<FromBuild>,
}

/// Create a bike.
///
/// With `build`, the bike comes with the build's parts in their slots and
/// the service rules from the templates that fit them (or those listed in
/// `build.rules`). Everything is created or nothing.
#[utoipa::path(
    post,
    path = "/bikes",
    tag = "bikes",
    request_body = CreateBike,
    responses(
        (status = 201, description = "Created", body = BikeDetail),
        (status = 422, description = "Validation failed, e.g. `invalid_name` or `invalid_price`; with `build`: `unknown_build`, `build_mismatch` (`bike_type` differs from the build's), `unknown_part` (a path that is not in the build or not added), `template_mismatch`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_bike(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateBike>,
) -> Result<(StatusCode, Json<BikeDetail>), ApiError> {
    let fields = Fields::from_new(req.fields)?;
    let mut tx = state.db.begin().await?;
    let bike_type = match &req.build {
        None => req.bike_type,
        Some(build) => {
            let of_build = builds::bike_type_of(&mut tx, build.id).await?;
            if req.bike_type.is_some_and(|t| t != of_build) {
                return Err(ApiError::invalid("build_mismatch"));
            }
            Some(of_build)
        }
    };
    let id = fields
        .insert(&mut *tx, auth.user_id, ComponentType::Bike, None)
        .await?;
    set_default(&mut tx, auth.user_id, id, req.is_default).await?;
    set_bike_type(&mut tx, id, bike_type).await?;
    if let Some(build) = req.build {
        builds::apply(&mut tx, auth.user_id, id, build).await?;
    }
    let bike = load_bike(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(bike)))
}

/// Get a bike with its mounted components.
#[utoipa::path(
    get,
    path = "/bikes/{id}",
    tag = "bikes",
    params(("id" = Uuid, Path, description = "Bike id")),
    responses(
        (status = 200, description = "The bike", body = BikeDetail),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_bike(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<BikeDetail>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(load_bike(&mut db, auth.user_id, id).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
struct UpdateBike {
    #[serde(flatten)]
    fields: FieldsPatch,
    /// `true` makes this the default bike and clears the flag on any other.
    is_default: Option<bool>,
    /// `null` clears it.
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<BikeType>)]
    bike_type: Option<Option<BikeType>>,
}

/// Update a bike (JSON merge patch).
#[utoipa::path(
    patch,
    path = "/bikes/{id}",
    tag = "bikes",
    params(("id" = Uuid, Path, description = "Bike id")),
    request_body = UpdateBike,
    responses(
        (status = 200, description = "Updated", body = BikeDetail),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`slot_in_use`: a part is mounted in a slot the new `bike_type` does not have (unmount it first)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed; `invalid_interval` if `retired_at` is before an open mount began", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_bike(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UpdateBike>,
) -> Result<Json<BikeDetail>, ApiError> {
    let mut tx = state.db.begin().await?;
    let stored = Fields::load_for_update(&mut *tx, auth.user_id, id, true).await?;
    let was_retired = stored.retired_at.is_some();
    let fields = stored.patched(req.fields)?;
    fields.update(&mut *tx, id).await?;
    if let (false, Some(at)) = (was_retired, fields.retired_at) {
        close_open_mounts(&mut *tx, id, at).await?;
    }
    if let Some(is_default) = req.is_default {
        set_default(&mut tx, auth.user_id, id, is_default).await?;
    }
    if let Some(bike_type) = req.bike_type {
        set_bike_type(&mut tx, id, bike_type).await?;
    }
    let bike = load_bike(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(Json(bike))
}

/// Delete a bike.
///
/// Components mounted on it are unmounted and lose the mount history on this
/// bike; its activities become unassigned. To keep the history, retire the
/// bike instead (`PATCH` with `retired_at`).
#[utoipa::path(
    delete,
    path = "/bikes/{id}",
    tag = "bikes",
    params(("id" = Uuid, Path, description = "Bike id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_bike(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    let deleted =
        sqlx::query("DELETE FROM component WHERE id = $1 AND user_id = $2 AND type = 'bike'")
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
