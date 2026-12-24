//! Response headers for browsers: who may call the API from a web page, and
//! what a browser may do with the answers.

use std::time::Duration;

use axum::{
    extract::State,
    http::{HeaderName, HeaderValue, Method, header},
    response::Response,
};
use tower_http::cors::CorsLayer;

use crate::AppState;

/// Lets the web app at `origin` call the API with its cookie when it has an
/// address of its own (`app.example.com` next to `api.example.com`). No other
/// page can. On the same address this changes nothing.
pub(crate) fn cors(origin: Option<HeaderValue>) -> CorsLayer {
    let Some(origin) = origin else {
        return CorsLayer::new();
    };
    CorsLayer::new()
        .allow_origin(origin)
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([header::CONTENT_TYPE])
        .expose_headers([header::RETRY_AFTER])
        // Browsers ask again after two hours at the latest.
        .max_age(Duration::from_hours(2))
}

/// The API answers with data about a user, never with pages.
pub(crate) async fn secure(State(state): State<AppState>, mut res: Response) -> Response {
    let headers = res.headers_mut();
    let mut add = |name: HeaderName, value: &'static str| {
        headers
            .entry(name)
            .or_insert(HeaderValue::from_static(value));
    };
    add(header::CACHE_CONTROL, "no-store");
    add(
        header::CONTENT_SECURITY_POLICY,
        "default-src 'none'; frame-ancestors 'none'",
    );
    add(
        HeaderName::from_static("cross-origin-resource-policy"),
        "same-site",
    );
    add(header::REFERRER_POLICY, "no-referrer");
    add(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    if state.cookie_secure {
        add(header::STRICT_TRANSPORT_SECURITY, "max-age=31536000");
    }
    res
}
