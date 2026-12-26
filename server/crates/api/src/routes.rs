use std::{any::Any, time::Duration};

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    middleware::map_response_with_state,
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::{Value, json};
use tower_http::{catch_panic::CatchPanicLayer, timeout::RequestBodyTimeoutLayer};
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;

use crate::{
    AppState, account, activities, auth, bikes, catalog, client_errors, components,
    error::ApiError,
    headers, integrations, maintenance, notifications,
    openapi::{self, ApiDoc},
    strava_imports,
};

/// How long a request body may stall. Uploads hold their user's slot (see
/// [`activities::upload::UploadSlots`]), so a lost connection must end.
const BODY_IDLE_TIMEOUT: Duration = Duration::from_mins(1);

/// The versioned API with its OpenAPI description.
pub fn api_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(ApiDoc::openapi()).nest(
        "/v1",
        auth::router()
            .merge(account::router())
            .merge(components::router())
            .merge(bikes::router())
            .merge(catalog::router())
            .merge(components::mounts::router())
            .merge(activities::router())
            .merge(maintenance::router())
            .merge(strava_imports::router())
            .merge(integrations::router())
            .merge(notifications::router())
            .merge(client_errors::router()),
    )
}

pub fn router(state: AppState) -> Router {
    let (api, mut spec) = api_router().split_for_parts();
    openapi::finish(&mut spec);
    let spec = Json(spec);
    let cors = headers::cors(state.web_origin.clone());
    let secure = map_response_with_state(state.clone(), headers::secure);
    Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/v1/openapi.json", get(move || async move { spec }))
        .merge(api)
        .with_state(state)
        .layer(RequestBodyTimeoutLayer::new(BODY_IDLE_TIMEOUT))
        .layer(CatchPanicLayer::custom(panicked))
        .layer(secure)
        .layer(cors)
}

/// A bug in a handler is a `500` like any other failure, not a dropped
/// connection.
fn panicked(panic: Box<dyn Any + Send>) -> Response {
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("unknown");
    ApiError::Internal(anyhow::anyhow!("handler panicked: {message}")).into_response()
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

#[cfg(test)]
mod tests {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    use super::*;

    #[tokio::test]
    async fn panics_become_problems() {
        async fn handler() {
            panic!("oops");
        }
        let app = Router::<()>::new()
            .route("/", get(handler))
            .layer(CatchPanicLayer::custom(panicked));
        let reply = app.oneshot(Request::new(Body::empty())).await.unwrap();
        assert_eq!(reply.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(reply.headers()["content-type"], "application/problem+json");
    }
}
