//! Errors that happen in the web app, in the browser of a user. The app
//! reports them here, and they go where the API's own logs go: the output,
//! and the OpenTelemetry backend if there is one (see [`crate::telemetry`]).
//! Nothing is stored.
//!
//! Reports need no session, as the sign-in can break as well. So anybody can
//! make them up: they are small and limited in number, and only warnings, as
//! errors wake somebody up.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use axum::{
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header},
};
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    AppState,
    auth::ClientAddr,
    error::{ApiError, JsonBody, Problem},
};

const MAX_BODY_BYTES: usize = 16 * 1024;
/// Longer texts are cut. In characters.
const MAX_SHORT: usize = 300;
const MAX_STACK: usize = 4000;

const WINDOW: Duration = Duration::from_hours(1);
/// Reports per window from one client, see [`ClientAddr`].
const MAX_PER_CLIENT: u32 = 30;
/// Reports per window from all clients together.
const MAX_TOTAL: u32 = 300;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(report_client_error))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
}

/// Counts the reports on this machine.
#[derive(Clone, Default)]
pub struct ReportLimits(Arc<Mutex<Option<Window>>>);

struct Window {
    since: Instant,
    total: u32,
    /// Never more entries than `MAX_TOTAL`.
    clients: HashMap<IpAddr, u32>,
}

impl ReportLimits {
    /// Takes one report, or says in how many seconds the next one fits.
    fn take(&self, client: Option<IpAddr>, now: Instant) -> Result<(), u64> {
        let mut window = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let window = match &mut *window {
            Some(window) if now.duration_since(window.since) < WINDOW => window,
            old => old.insert(Window {
                since: now,
                total: 0,
                clients: HashMap::new(),
            }),
        };
        let of_client = client.and_then(|ip| window.clients.get(&ip)).copied();
        if window.total >= MAX_TOTAL || of_client.is_some_and(|n| n >= MAX_PER_CLIENT) {
            let left = WINDOW.saturating_sub(now.duration_since(window.since));
            return Err(left.as_secs() + 1);
        }
        window.total += 1;
        if let Some(ip) = client {
            *window.clients.entry(ip).or_default() += 1;
        }
        if window.total == MAX_TOTAL {
            tracing::warn!("too many errors in clients, more are dropped for now");
        }
        Ok(())
    }
}

/// An error in a client. Must not hold personal data: no texts from the
/// screen, and addresses without their query.
#[derive(Deserialize, ToSchema)]
struct ClientError {
    /// Class of the error.
    #[schema(example = "TypeError")]
    name: String,
    #[schema(example = "Cannot read properties of undefined (reading 'id')")]
    message: String,
    /// Where it happened in the code, one call per line.
    #[serde(default)]
    stack: Option<String>,
    /// The page as a route, without ids.
    #[serde(default)]
    #[schema(example = "/(app)/bikes/[id]")]
    page: Option<String>,
    /// Version of the client.
    #[schema(example = "v0.2.0 (abc1234)")]
    version: String,
}

/// Report an error that happened in the web app.
///
/// It is written to the server's log and not stored.
#[utoipa::path(
    post,
    path = "/client-errors",
    tag = "client-errors",
    security(()),
    request_body = ClientError,
    responses(
        (status = 204, description = "Noted"),
        (status = 413, description = "`payload_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Too many reports from this client or altogether; see `Retry-After`", body = Problem, content_type = "application/problem+json",
            headers(("Retry-After" = u64, description = "Seconds until the next report is taken"))),
    ),
)]
async fn report_client_error(
    State(state): State<AppState>,
    ClientAddr(client): ClientAddr,
    headers: HeaderMap,
    JsonBody(error): JsonBody<ClientError>,
) -> Result<StatusCode, ApiError> {
    state
        .client_errors
        .take(client, Instant::now())
        .map_err(|retry_after| ApiError::TooManyRequests { retry_after })?;

    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|agent| cut(agent, MAX_SHORT));
    // Names from OpenTelemetry's conventions where there are some.
    tracing::warn!(
        exception.type = cut(&error.name, MAX_SHORT),
        exception.message = cut(&error.message, MAX_SHORT),
        exception.stacktrace = error.stack.as_deref().map(|stack| cut(stack, MAX_STACK)),
        page = error.page.as_deref().map(|page| cut(page, MAX_SHORT)),
        client.version = cut(&error.version, MAX_SHORT),
        user_agent.original = user_agent,
        "error in the web app"
    );
    Ok(StatusCode::NO_CONTENT)
}

/// The first `max` characters.
fn cut(text: &str, max: usize) -> &str {
    text.char_indices()
        .nth(max)
        .map_or(text, |(end, _)| text.get(..end).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(last: u8) -> IpAddr {
        [203, 0, 113, last].into()
    }

    #[test]
    fn limits_each_client_until_the_window_ends() {
        let limits = ReportLimits::default();
        let start = Instant::now();
        for _ in 0..MAX_PER_CLIENT {
            assert_eq!(limits.take(Some(ip(1)), start), Ok(()));
        }
        assert_eq!(limits.take(Some(ip(1)), start), Err(3601));
        assert_eq!(limits.take(Some(ip(2)), start), Ok(()));
        assert_eq!(limits.take(Some(ip(1)), start + WINDOW), Ok(()));
    }

    #[test]
    fn limits_all_clients_together() {
        let limits = ReportLimits::default();
        let start = Instant::now();
        // Without an address, only this limit applies.
        for _ in 0..MAX_TOTAL {
            assert_eq!(limits.take(None, start), Ok(()));
        }
        assert_eq!(limits.take(Some(ip(1)), start), Err(3601));
    }

    #[test]
    fn cuts_between_characters() {
        assert_eq!(cut("Räder", 2), "Rä");
        assert_eq!(cut("Räder", 5), "Räder");
    }
}
