use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use serde_json::{Value, json};
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;

use crate::{
    AppState, activities, auth, bike_log, bikes, builds, catalog, components, conflicts, deferrals,
    file_import, integrations, notification_settings, notification_snooze,
    openapi::{self, ApiDoc},
    service_rules, services, strava_imports,
};

/// The versioned API with its OpenAPI description.
pub fn api_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(ApiDoc::openapi()).nest(
        "/v1",
        auth::router()
            .merge(components::router())
            .merge(bikes::router())
            .merge(bike_log::router())
            .merge(catalog::router())
            .merge(builds::router())
            .merge(components::mounts::router())
            .merge(activities::router())
            .merge(file_import::router())
            .merge(conflicts::router())
            .merge(services::router())
            .merge(service_rules::router())
            .merge(deferrals::router())
            .merge(strava_imports::router())
            .merge(integrations::router())
            .merge(notification_settings::router())
            .merge(notification_snooze::router()),
    )
}

pub fn router(state: AppState) -> Router {
    let (api, mut spec) = api_router().split_for_parts();
    openapi::finish(&mut spec);
    let spec = Json(spec);
    Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/v1/openapi.json", get(move || async move { spec }))
        .merge(api)
        .with_state(state)
}

/// Liveness: the process is up.
async fn healthz() -> Json<Value> {
    Json(json!({ "status": "ok", "version": env!("CARGO_PKG_VERSION") }))
}

/// Readiness: the database is reachable.
async fn readyz(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    match sqlx::query("SELECT 1").execute(&state.db).await {
        Ok(_) => (StatusCode::OK, Json(json!({ "status": "ok" }))),
        Err(err) => {
            tracing::warn!(error = %err, "readiness check failed");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "status": "unavailable" })),
            )
        }
    }
}
