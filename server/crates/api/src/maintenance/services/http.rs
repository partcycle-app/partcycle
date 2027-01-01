//! `/v1/services`.

use axum::{Json, extract::State, http::StatusCode};
use domain::{
    measurement::MeasurementKind,
    service::{ChainCondition, ServiceKind},
    timestamp::Timestamp,
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use super::store::{self, NewService, Service};
use crate::{
    AppState,
    auth::CurrentUser,
    components::{mounts::store as mounts, store as components},
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
    fields::{self, MAX_NOTES_LEN, nullable},
    maintenance::measurements::store::NewMeasurement,
    pagination::{Page, PageParams, parse_time_id, time_id_key},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(create_service))
        .routes(routes!(get_service, update_service, delete_service))
        .routes(routes!(list_component_services))
}

/// A measurement taken at the service, at the service's time.
#[derive(Debug, Deserialize, ToSchema)]
struct ServiceMeasurement {
    kind: MeasurementKind,
    #[schema(example = 0.35)]
    value: f64,
    #[serde(default)]
    #[schema(example = "reference_chain")]
    tool: Option<String>,
    #[serde(default)]
    notes: Option<String>,
}

impl From<ServiceMeasurement> for NewMeasurement {
    fn from(m: ServiceMeasurement) -> Self {
        Self {
            kind: m.kind,
            value: m.value,
            tool: m.tool,
            notes: m.notes,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateService {
    /// The bike or component that was serviced.
    component_id: Uuid,
    kind: ServiceKind,
    performed_at: Timestamp,
    /// A consumable from the catalog, e.g. the wax used.
    #[serde(default)]
    product_id: Option<Uuid>,
    /// How the chain was before this waxing; only for the kind `wax`.
    #[serde(default)]
    condition_before: Option<ChainCondition>,
    /// The chain was ridden in the wet since the waxing before.
    #[serde(default)]
    wet_before: bool,
    #[serde(default)]
    notes: Option<String>,
    /// Measurements taken at the same time, e.g. chain elongation.
    #[serde(default)]
    measurements: Vec<ServiceMeasurement>,
    /// A component of the same type from stock that takes the serviced one's
    /// place at `performed_at`, e.g. the other chain after waxing this one.
    #[serde(default)]
    replacement_id: Option<Uuid>,
}

/// Record a service, optionally with measurements and a swap.
///
/// Service rules of the same kind on the component count from the latest
/// service, so recording one resets them. If the swap is refused, the service
/// is not recorded either.
#[utoipa::path(
    post,
    path = "/services",
    tag = "services",
    request_body = CreateService,
    responses(
        (status = 201, description = "Recorded", body = Service),
        (status = 409, description = "Swap rejected: `not_mounted`, `already_mounted` (replacement), `mount_overlap`, `mount_cycle` or `component_retired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed, e.g. `unknown_component`, `kind_not_allowed` (see `service_kinds` of the component types), `unknown_product`, `product_not_consumable`, `condition_not_allowed` (not a waxing), `measurement_kind_mismatch`, `invalid_value`; for the swap `unknown_replacement`, `type_mismatch`, `invalid_interval`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_service(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateService>,
) -> Result<(StatusCode, Json<Service>), ApiError> {
    let new = NewService {
        component_id: req.component_id,
        kind: req.kind,
        performed_at: req.performed_at.0,
        product_id: req.product_id,
        condition_before: req.condition_before,
        wet_before: req.wet_before,
        notes: req.notes,
        measurements: req.measurements.into_iter().map(Into::into).collect(),
    };
    let mut tx = state.db.begin().await?;
    let service = store::create(&mut tx, &state.jobs, auth.user_id, new).await?;
    if let Some(replacement) = req.replacement_id {
        mounts::replace(
            &mut tx,
            auth.user_id,
            service.component_id,
            replacement,
            service.performed_at.0,
            false,
        )
        .await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(service)))
}

/// Get a service with the measurements taken at it.
#[utoipa::path(
    get,
    path = "/services/{id}",
    tag = "services",
    params(("id" = Uuid, Path, description = "Service id")),
    responses(
        (status = 200, description = "The service", body = Service),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_service(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<Service>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(store::load(&mut db, auth.user_id, id, false).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
struct UpdateService {
    kind: Option<ServiceKind>,
    /// Measurements taken at the service move along, unless they have been
    /// given a time of their own.
    performed_at: Option<Timestamp>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Uuid>)]
    product_id: Option<Option<Uuid>>,
    /// Both are dropped when a waxing becomes another kind.
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<ChainCondition>)]
    condition_before: Option<Option<ChainCondition>>,
    wet_before: Option<bool>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    notes: Option<Option<String>>,
}

/// Correct a service (JSON merge patch).
#[utoipa::path(
    patch,
    path = "/services/{id}",
    tag = "services",
    params(("id" = Uuid, Path, description = "Service id")),
    request_body = UpdateService,
    responses(
        (status = 200, description = "Updated", body = Service),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed, e.g. `unknown_product` or `condition_not_allowed` (not a waxing)", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_service(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UpdateService>,
) -> Result<Json<Service>, ApiError> {
    let mut tx = state.db.begin().await?;
    let mut service = store::load(&mut tx, auth.user_id, id, true).await?;
    if let Some(kind) = req.kind {
        store::check_kind(&mut tx, auth.user_id, service.component_id, kind).await?;
        service.kind = kind;
        if kind != ServiceKind::Wax {
            service.condition_before = None;
            service.wet_before = false;
        }
    }
    if let Some(at) = req.performed_at {
        service.performed_at = at;
    }
    if let Some(product) = req.product_id {
        store::check_product(&mut tx, product).await?;
        service.product_id = product;
    }
    if let Some(condition) = req.condition_before {
        service.condition_before = condition;
    }
    if let Some(wet) = req.wet_before {
        service.wet_before = wet;
    }
    store::check_condition(service.kind, service.condition_before, service.wet_before)?;
    if let Some(notes) = req.notes {
        service.notes = fields::optional_text(notes.as_deref(), MAX_NOTES_LEN, "invalid_notes")?;
    }
    store::update(&mut tx, &mut service).await?;
    tx.commit().await?;
    Ok(Json(service))
}

/// Delete a service.
///
/// Measurements taken at it stay, without the link.
#[utoipa::path(
    delete,
    path = "/services/{id}",
    tag = "services",
    params(("id" = Uuid, Path, description = "Service id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_service(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    store::delete(&state.db, auth.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ServiceFilter {
    /// Only services of this kind, e.g. `wax`.
    kind: Option<ServiceKind>,
}

/// Service history of a component.
#[utoipa::path(
    get,
    path = "/components/{id}/services",
    tag = "services",
    params(("id" = Uuid, Path, description = "Bike or component id"), ServiceFilter, PageParams),
    responses(
        (status = 200, description = "Services, newest first", body = Page<Service>),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_component_services(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    QueryParams(filter): QueryParams<ServiceFilter>,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<Service>>, ApiError> {
    let limit = page.limit()?;
    let after = parse_time_id(&page)?;
    let mut db = state.db.acquire().await?;
    components::check_owned(&mut db, auth.user_id, id).await?;
    let services = store::history(&mut db, id, filter.kind, after, i64::from(limit) + 1).await?;
    Ok(Json(Page::new(services, limit, |s| {
        time_id_key(s.performed_at.0, s.id)
    })))
}
