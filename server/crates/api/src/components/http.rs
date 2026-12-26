//! `/v1/component-types` and `/v1/components`.

use axum::{Json, extract::State, http::StatusCode};
use domain::{part::ComponentType, timestamp::Timestamp};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use super::{
    fields::{self, Fields, FieldsPatch, NewFields},
    mounts,
    store::{self, Component, Status},
    types::{self, ComponentTypeEntry},
    usage::{self, TimeOnBike, UsagePoint},
    wear::{self, Wear},
};
use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
    fields::nullable,
    pagination::{Page, PageParams, parse_id},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_component_types))
        .routes(routes!(list_components, create_component))
        .routes(routes!(get_component, update_component, delete_component))
        .routes(routes!(get_usage_history))
}

/// List component types.
///
/// A small fixed catalog, always returned on a single page.
#[utoipa::path(
    get,
    path = "/component-types",
    tag = "component-types",
    responses((status = 200, description = "All component types", body = Page<ComponentTypeEntry>)),
)]
async fn list_component_types(
    State(state): State<AppState>,
    _auth: CurrentUser,
) -> Result<Json<Page<ComponentTypeEntry>>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(Page::single(types::load_all(&mut db).await?)))
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ListComponentsParams {
    /// Only components of this type, e.g. `chain`.
    r#type: Option<ComponentType>,
    /// `active` (default), `retired` or `all`.
    #[serde(default)]
    #[param(inline)]
    status: Status,
}

/// List components (everything except bikes).
#[utoipa::path(
    get,
    path = "/components",
    tag = "components",
    params(ListComponentsParams, PageParams),
    responses(
        (status = 200, description = "Components in creation order", body = Page<Component>),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_components(
    State(state): State<AppState>,
    auth: CurrentUser,
    QueryParams(filter): QueryParams<ListComponentsParams>,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<Component>>, ApiError> {
    let limit = page.limit()?;
    let after = parse_id(&page)?;
    let mut db = state.db.acquire().await?;
    let components = store::list(
        &mut db,
        auth.user_id,
        filter.r#type,
        filter.status,
        after,
        i64::from(limit) + 1,
    )
    .await?;
    Ok(Json(Page::new(components, limit, |c| c.id.to_string())))
}

/// Where to mount a new component right away.
#[derive(Debug, Deserialize, ToSchema)]
struct InitialMount {
    parent_id: Uuid,
    /// A slot of the parent's type that takes this component's type.
    #[schema(example = "chain")]
    slot: String,
    mounted_at: Timestamp,
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateComponent {
    /// Any type but `bike` (bikes have their own endpoint); `unknown_type`
    /// otherwise.
    #[schema(value_type = ComponentType)]
    r#type: String,
    #[serde(flatten)]
    fields: NewFields,
    /// Model from the parts catalog; must be of the same type.
    #[serde(default)]
    catalog_item_id: Option<Uuid>,
    /// A subtype of the component type (`unknown_subtype` otherwise);
    /// defaults to the catalog entry's.
    #[serde(default)]
    subtype: Option<String>,
    /// Mount the new component in the same step.
    #[serde(default)]
    mount: Option<InitialMount>,
}

/// Create a component, optionally mounted right away.
#[utoipa::path(
    post,
    path = "/components",
    tag = "components",
    request_body = CreateComponent,
    responses(
        (status = 201, description = "Created", body = Component),
        (status = 409, description = "Mount rejected: `slot_occupied`, `mount_cycle` or `component_retired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed, e.g. `unknown_type`, `catalog_item_mismatch`, `unknown_subtype`, `invalid_slot`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateComponent>,
) -> Result<(StatusCode, Json<Component>), ApiError> {
    let fields = Fields::from_new(req.fields)?;
    // Parsed here, not by serde, so an unknown type is `unknown_type` like
    // `bike` rather than a generic `invalid_body`.
    let r#type = ComponentType::parse(&req.r#type)
        .filter(|t| *t != ComponentType::Bike)
        .ok_or(ApiError::invalid("unknown_type"))?;
    let mut tx = state.db.begin().await?;
    let id = store::create(
        &mut tx,
        auth.user_id,
        r#type,
        &fields,
        req.catalog_item_id,
        req.subtype,
    )
    .await?;
    if let Some(m) = req.mount {
        mounts::mount(
            &mut tx,
            auth.user_id,
            id,
            m.parent_id,
            m.slot,
            m.mounted_at.0,
        )
        .await?;
    }
    let component = store::load(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(component)))
}

/// Get a component with its usage and current mount.
#[utoipa::path(
    get,
    path = "/components/{id}",
    tag = "components",
    params(("id" = Uuid, Path, description = "Component id")),
    responses(
        (status = 200, description = "The component", body = ComponentDetail),
        (status = 404, description = "`not_found`, also for bikes (see `/v1/bikes/{id}`)", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<ComponentDetail>, ApiError> {
    let mut db = state.db.acquire().await?;
    let component = store::load(&mut db, auth.user_id, id).await?;
    let wear = wear::summary(&mut db, id, component.r#type).await?;
    Ok(Json(ComponentDetail { component, wear }))
}

/// A component with how far it has worn.
#[derive(Debug, Serialize, ToSchema)]
pub struct ComponentDetail {
    #[serde(flatten)]
    pub component: Component,
    /// One entry per measurement kind of the component's type that has a
    /// measurement or a limit, e.g. chain elongation for a chain. Empty
    /// for types without measurements.
    pub wear: Vec<Wear>,
}

/// How far a component had been ridden when.
#[derive(Debug, Serialize, ToSchema)]
struct UsageHistory {
    /// Oldest first, each moment once.
    points: Vec<UsagePoint>,
    /// Where it was ridden, oldest first. Each start and end is one of the points.
    bikes: Vec<TimeOnBike>,
}

/// Get a component's usage at each moment of its history.
///
/// The moments are its services, its measurements, and when it was mounted
/// and unmounted or changed bikes with what it hangs on; match them by time. Computed on read, so it follows
/// corrected mounts and rides.
#[utoipa::path(
    get,
    path = "/components/{id}/usage-history",
    tag = "components",
    params(("id" = Uuid, Path, description = "Bike or component id")),
    responses(
        (status = 200, description = "The usage over time", body = UsageHistory),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_usage_history(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<UsageHistory>, ApiError> {
    let mut db = state.db.acquire().await?;
    store::check_owned(&mut db, auth.user_id, id).await?;
    let points = usage::history(&mut *db, id).await?;
    let bikes = usage::times_on_bikes(&mut *db, id).await?;
    Ok(Json(UsageHistory { points, bikes }))
}

#[derive(Debug, Deserialize, ToSchema)]
struct UpdateComponent {
    #[serde(flatten)]
    fields: FieldsPatch,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Uuid>)]
    catalog_item_id: Option<Option<Uuid>>,
    /// `null` clears it. A subtype that is not serviceable (rigid fork) is
    /// refused while the component has rules (`409 rules_exist`).
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    subtype: Option<Option<String>>,
}

/// Update a component (JSON merge patch).
///
/// The type cannot change. Setting `retired_at` closes the open mounts of the
/// component and of everything mounted on it.
#[utoipa::path(
    patch,
    path = "/components/{id}",
    tag = "components",
    params(("id" = Uuid, Path, description = "Component id")),
    request_body = UpdateComponent,
    responses(
        (status = 200, description = "Updated", body = Component),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`rules_exist`: the new subtype is not serviceable (rigid fork); delete the rules first", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed, e.g. `catalog_item_mismatch`, `unknown_subtype` or `invalid_interval`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UpdateComponent>,
) -> Result<Json<Component>, ApiError> {
    let mut tx = state.db.begin().await?;
    fields::patch(&mut tx, auth.user_id, id, false, req.fields).await?;
    if req.subtype.is_some() || req.catalog_item_id.is_some() {
        let part = store::part_kind(&mut tx, auth.user_id, id)
            .await?
            .ok_or_else(ApiError::not_found)?;
        if let Some(subtype) = req.subtype {
            store::set_subtype(&mut tx, id, part.r#type, subtype).await?;
        }
        if let Some(item) = req.catalog_item_id {
            store::set_catalog_item(&mut tx, id, part.r#type, item).await?;
        }
    }
    let component = store::load(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(Json(component))
}

/// Delete a component.
///
/// Its mount history goes with it, and so do the mounts of anything that hung
/// on it. To keep the history, retire it instead (`PATCH` with `retired_at`).
#[utoipa::path(
    delete,
    path = "/components/{id}",
    tag = "components",
    params(("id" = Uuid, Path, description = "Component id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    store::delete(&state.db, auth.user_id, id, false).await?;
    Ok(StatusCode::NO_CONTENT)
}
