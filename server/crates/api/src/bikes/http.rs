//! `/v1/bikes`.

use axum::{Json, extract::State, http::StatusCode};
use domain::{
    part::{BikeType, ComponentType},
    timestamp::Timestamp,
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    build::{self, AddBuild, FromBuild},
    log::{self, LogEntry},
    retire::{self, PartsGoTo},
    store::{self, Bike, BikeDetail},
};
use crate::{
    AppState,
    auth::CurrentUser,
    catalog::builds,
    components::{
        fields::{self, Fields, FieldsPatch, NewFields},
        store::{self as components, Status},
    },
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
    fields::nullable,
    pagination::{Page, PageParams, parse_id, parse_time_id, time_id_key},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_bikes, create_bike))
        .routes(routes!(get_bike, update_bike, delete_bike))
        .routes(routes!(retire_bike))
        .routes(routes!(restore_bike))
        .routes(routes!(add_build))
        .routes(routes!(get_bike_log))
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
    let after = parse_id(&page)?;
    let mut db = state.db.acquire().await?;
    let bikes = store::list(
        &mut db,
        auth.user_id,
        filter.status,
        after,
        i64::from(limit) + 1,
    )
    .await?;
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
        (status = 422, description = "Validation failed, e.g. `invalid_name` or `invalid_price`; with `build`: `unknown_build`, `build_mismatch` (`bike_type` differs from the build's), `unknown_part` (a path that is not in the build or not added), or what `POST /v1/service-rules` answers for a rule, e.g. `template_mismatch`", body = Problem, content_type = "application/problem+json"),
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
        Some(from) => {
            let of_build = builds::bike_type_of(&mut tx, from.selection.id).await?;
            if req.bike_type.is_some_and(|t| t != of_build) {
                return Err(ApiError::invalid("build_mismatch"));
            }
            Some(of_build)
        }
    };
    let id = fields
        .insert(&mut *tx, auth.user_id, ComponentType::Bike, None)
        .await?;
    store::set_default(&mut tx, auth.user_id, id, req.is_default).await?;
    store::set_type(&mut tx, id, bike_type).await?;
    if let Some(from) = req.build {
        build::apply(&mut tx, auth.user_id, id, from).await?;
    }
    let bike = store::load(&mut tx, auth.user_id, id).await?;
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
    Ok(Json(store::load(&mut db, auth.user_id, id).await?))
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
    fields::patch(&mut tx, auth.user_id, id, true, req.fields).await?;
    if let Some(is_default) = req.is_default {
        store::set_default(&mut tx, auth.user_id, id, is_default).await?;
    }
    if let Some(bike_type) = req.bike_type {
        store::set_type(&mut tx, id, bike_type).await?;
    }
    let bike = store::load(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(Json(bike))
}

/// Add the usual parts to a bike without any.
///
/// For bikes that came with an import. The bike gets the build's parts in
/// their slots, the service rules from the templates that fit them and that
/// it doesn't have yet (or those listed in `rules`), and the build's
/// `bike_type`. The rules count from now on, whatever `since` says.
/// Everything is added or nothing.
#[utoipa::path(
    post,
    path = "/bikes/{id}/build",
    tag = "bikes",
    params(("id" = Uuid, Path, description = "Bike id")),
    request_body = AddBuild,
    responses(
        (status = 200, description = "Added", body = BikeDetail),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`has_parts`: a part is mounted on the bike; `component_retired`; `rule_exists` (a listed rule that the bike has already)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`unknown_build`, `unknown_part` (a path that is not in the build or not added), or what `POST /v1/service-rules` answers for a rule, e.g. `template_mismatch`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn add_build(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<AddBuild>,
) -> Result<Json<BikeDetail>, ApiError> {
    let mut tx = state.db.begin().await?;
    build::add(&mut tx, auth.user_id, id, req).await?;
    let bike = store::load(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(Json(bike))
}

#[derive(Debug, Deserialize, ToSchema)]
struct RetireBike {
    /// When it was sold, broken or given away.
    at: Timestamp,
    parts: PartsGoTo,
}

/// Retire a bike.
///
/// It keeps its rides, distance and history, but is left out of lists,
/// reminders and new rides: it stops being the default bike. Its parts go
/// to stock or are retired with it.
#[utoipa::path(
    post,
    path = "/bikes/{id}/retire",
    tag = "bikes",
    params(("id" = Uuid, Path, description = "Bike id")),
    request_body = RetireBike,
    responses(
        (status = 200, description = "Retired", body = BikeDetail),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`already_retired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_interval`: `at` is not after a part was mounted", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn retire_bike(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<RetireBike>,
) -> Result<Json<BikeDetail>, ApiError> {
    let mut tx = state.db.begin().await?;
    retire::retire(&mut tx, auth.user_id, id, req.at.0, req.parts).await?;
    let bike = store::load(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(Json(bike))
}

/// Bring a retired bike back.
///
/// The parts that came off when it was retired go back on as if they had
/// never been off. Parts that were used elsewhere, retired on their own or
/// replaced since stay as they are. The bike becomes the default bike if
/// there is none.
#[utoipa::path(
    post,
    path = "/bikes/{id}/restore",
    tag = "bikes",
    params(("id" = Uuid, Path, description = "Bike id")),
    responses(
        (status = 200, description = "Back in use", body = BikeDetail),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`not_retired`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn restore_bike(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<BikeDetail>, ApiError> {
    let mut tx = state.db.begin().await?;
    retire::restore(&mut tx, auth.user_id, id).await?;
    let bike = store::load(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(Json(bike))
}

/// Delete a bike.
///
/// Components mounted on it are unmounted and lose the mount history on this
/// bike; its activities become unassigned. To keep the history, retire the
/// bike instead (`POST /bikes/{id}/retire`).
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
    components::delete(&state.db, auth.user_id, id, true).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Get the log of a bike.
///
/// Services, measurements and mount changes of the bike and of every part
/// mounted on it now, newest first, wherever they happened. A part that
/// comes off takes its entries along. `bike` on each entry names the bike
/// the part was on at the time.
#[utoipa::path(
    get,
    path = "/bikes/{id}/log",
    tag = "bikes",
    params(("id" = Uuid, Path, description = "Bike id"), PageParams),
    responses(
        (status = 200, description = "Log entries, newest first", body = Page<LogEntry>),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_bike_log(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<LogEntry>>, ApiError> {
    let limit = page.limit()?;
    let after = parse_time_id(&page)?;
    let mut db = state.db.acquire().await?;
    let entries = log::load(&mut db, auth.user_id, id, after, i64::from(limit) + 1).await?;
    Ok(Json(Page::new(entries, limit, |e| {
        time_id_key(e.at.0, e.id)
    })))
}
