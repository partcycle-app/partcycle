//! `/v1/measurements`.

use axum::{Json, extract::State, http::StatusCode};
use domain::{measurement::MeasurementKind, timestamp::Timestamp};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use super::store::{self, Measurement, NewMeasurement};
use crate::{
    AppState,
    auth::CurrentUser,
    components::store as components,
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
    fields::{self, MAX_NOTES_LEN, nullable},
    pagination::{Page, PageParams, parse_time_id, time_id_key},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(create_measurement))
        .routes(routes!(
            get_measurement,
            update_measurement,
            delete_measurement
        ))
        .routes(routes!(list_component_measurements))
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateMeasurement {
    component_id: Uuid,
    kind: MeasurementKind,
    /// In the kind's unit: percent for chain elongation, else millimetres.
    #[schema(example = 0.35)]
    value: f64,
    measured_at: Timestamp,
    /// How it was measured, lowercase snake case, e.g. `checker_tool`,
    /// `reference_chain` or `caliper`.
    #[serde(default)]
    #[schema(example = "checker_tool")]
    tool: Option<String>,
    #[serde(default)]
    notes: Option<String>,
}

/// Record a measurement without a service.
#[utoipa::path(
    post,
    path = "/measurements",
    tag = "measurements",
    request_body = CreateMeasurement,
    responses(
        (status = 201, description = "Recorded", body = Measurement),
        (status = 422, description = "Validation failed, e.g. `unknown_component`, `measurement_kind_mismatch`, `invalid_value`, `invalid_tool`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_measurement(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateMeasurement>,
) -> Result<(StatusCode, Json<Measurement>), ApiError> {
    let mut tx = state.db.begin().await?;
    let new = NewMeasurement {
        kind: req.kind,
        value: req.value,
        tool: req.tool,
        notes: req.notes,
    };
    let measurement = store::create(
        &mut tx,
        &state.jobs,
        auth.user_id,
        req.component_id,
        req.measured_at.0,
        new,
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(measurement)))
}

/// Get a measurement.
#[utoipa::path(
    get,
    path = "/measurements/{id}",
    tag = "measurements",
    params(("id" = Uuid, Path, description = "Measurement id")),
    responses(
        (status = 200, description = "The measurement", body = Measurement),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_measurement(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<Measurement>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(store::load(&mut db, auth.user_id, id, false).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
struct UpdateMeasurement {
    #[schema(example = 0.4)]
    value: Option<f64>,
    measured_at: Option<Timestamp>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    tool: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    notes: Option<Option<String>>,
}

/// Correct a measurement (JSON merge patch). The kind cannot change.
#[utoipa::path(
    patch,
    path = "/measurements/{id}",
    tag = "measurements",
    params(("id" = Uuid, Path, description = "Measurement id")),
    request_body = UpdateMeasurement,
    responses(
        (status = 200, description = "Updated", body = Measurement),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_value`, `invalid_tool` or `invalid_notes`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_measurement(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UpdateMeasurement>,
) -> Result<Json<Measurement>, ApiError> {
    let mut tx = state.db.begin().await?;
    let mut m = store::load(&mut tx, auth.user_id, id, true).await?;
    if let Some(value) = req.value {
        m.value = store::check_value(m.kind, value)?;
    }
    if let Some(at) = req.measured_at {
        m.measured_at = at;
    }
    if let Some(tool) = req.tool {
        m.tool = store::check_tool(tool)?;
    }
    if let Some(notes) = req.notes {
        m.notes = fields::optional_text(notes.as_deref(), MAX_NOTES_LEN, "invalid_notes")?;
    }
    store::update(&mut tx, &m).await?;
    let m = store::load(&mut tx, auth.user_id, id, true).await?;
    tx.commit().await?;
    Ok(Json(m))
}

/// Delete a measurement.
#[utoipa::path(
    delete,
    path = "/measurements/{id}",
    tag = "measurements",
    params(("id" = Uuid, Path, description = "Measurement id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_measurement(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    store::delete(&state.db, auth.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct MeasurementFilter {
    /// Only measurements of this kind.
    #[param(inline)]
    kind: Option<MeasurementKind>,
}

/// Measurements of a component.
#[utoipa::path(
    get,
    path = "/components/{id}/measurements",
    tag = "measurements",
    params(("id" = Uuid, Path, description = "Component id"), MeasurementFilter, PageParams),
    responses(
        (status = 200, description = "Measurements, newest first", body = Page<Measurement>),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_component_measurements(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    QueryParams(filter): QueryParams<MeasurementFilter>,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<Measurement>>, ApiError> {
    let limit = page.limit()?;
    let after = parse_time_id(&page)?;
    let mut db = state.db.acquire().await?;
    components::check_owned(&mut db, auth.user_id, id).await?;
    let measurements =
        store::history(&mut db, id, filter.kind, after, i64::from(limit) + 1).await?;
    Ok(Json(Page::new(measurements, limit, |m| {
        time_id_key(m.measured_at.0, m.id)
    })))
}
