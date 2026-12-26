//! Logs and traces: always to the output, and to an OpenTelemetry backend
//! when one is configured.
//!
//! The exporters read the standard variables themselves:
//! `OTEL_EXPORTER_OTLP_ENDPOINT` turns them on, `OTEL_EXPORTER_OTLP_HEADERS`
//! holds the credentials. They send in batches from threads of their own, so
//! a slow or missing backend holds up no request.
//!
//! The backend is somebody else's computer. Personal data stays out of it:
//! requests are named by their route, not by their address, which can hold
//! tokens, and events that need an email or IP address have the target
//! [`PRIVATE`], which is never sent.

use std::time::Duration;

use anyhow::Context;
use axum::{
    extract::{MatchedPath, Request},
    response::Response,
};
use opentelemetry::trace::TracerProvider;
use opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge;
use opentelemetry_otlp::{LogExporter, SpanExporter, WithHttpConfig};
use opentelemetry_sdk::{Resource, logs::SdkLoggerProvider, trace::SdkTracerProvider};
use tracing::{Metadata, Span, field::Empty, level_filters::LevelFilter};
use tracing_subscriber::{
    EnvFilter, Layer, filter::filter_fn, layer::SubscriberExt, util::SubscriberInitExt,
};

use crate::tls;

/// Target of events with personal data. They only go to the app's output.
pub const PRIVATE: &str = "api::private";

/// Whose events and spans are sent. Libraries that are not listed might log
/// addresses or payloads, and the exporters must not report on themselves.
const SENT: [&str; 5] = ["api", "import", "riverqueue", "sqlx", "tower_http"];

const SEND_TIMEOUT: Duration = Duration::from_secs(5);
/// For each of the two exporters, on top of the time that jobs and requests
/// get to finish (`JOB_STOP_TIMEOUT_SECS`).
const LAST_SEND_TIMEOUT: Duration = Duration::from_secs(3);

/// Sends what is left when the app stops.
#[must_use = "the last logs are only sent by `shutdown`"]
pub struct Telemetry {
    exporters: Option<(SdkLoggerProvider, SdkTracerProvider)>,
}

/// Starts logging. Must run outside of the async runtime, like
/// [`Telemetry::shutdown`].
pub fn init() -> anyhow::Result<Telemetry> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let output = tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer());
    let on = std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT").is_ok_and(|url| !url.trim().is_empty());
    if !on {
        output.init();
        return Ok(Telemetry { exporters: None });
    }

    let http = reqwest::blocking::Client::builder()
        .tls_backend_preconfigured(tls::client_config()?)
        .timeout(SEND_TIMEOUT)
        .build()?;
    let resource = resource();
    let logs = LogExporter::builder()
        .with_http()
        .with_http_client(http.clone())
        .build()
        .context("cannot send logs, check the OTEL_ variables")?;
    let logs = SdkLoggerProvider::builder()
        .with_resource(resource.clone())
        .with_batch_exporter(logs)
        .build();
    let traces = SpanExporter::builder()
        .with_http()
        .with_http_client(http)
        .build()
        .context("cannot send traces, check the OTEL_ variables")?;
    let traces = SdkTracerProvider::builder()
        .with_resource(resource)
        .with_batch_exporter(traces)
        .build();

    let spans = tracing_opentelemetry::layer()
        .with_tracer(traces.tracer("api"))
        .with_location(false)
        .with_threads(false)
        .with_target(false)
        // Events are sent as logs, which name their trace.
        .with_filter(filter_fn(|meta| meta.is_span() && is_sent(meta)));
    let events = OpenTelemetryTracingBridge::new(&logs)
        .with_filter(filter_fn(|meta| meta.is_event() && is_sent(meta)));
    output.with(spans).with(events).init();
    Ok(Telemetry {
        exporters: Some((logs, traces)),
    })
}

fn resource() -> Resource {
    // Reads `OTEL_SERVICE_NAME` and `OTEL_RESOURCE_ATTRIBUTES`.
    let resource = Resource::builder();
    if std::env::var_os("OTEL_SERVICE_NAME").is_some() {
        resource.build()
    } else {
        resource.with_service_name("partcycle-api").build()
    }
}

/// `RUST_LOG` can ask for less than `INFO`, but not for more: debug output
/// holds SQL and whole requests.
fn is_sent(meta: &Metadata<'_>) -> bool {
    let root = meta.target().split("::").next().unwrap_or_default();
    *meta.level() <= LevelFilter::INFO && meta.target() != PRIVATE && SENT.contains(&root)
}

impl Telemetry {
    pub fn shutdown(self) {
        let Some((logs, traces)) = self.exporters else {
            return;
        };
        // The output still works, the exporters don't report on themselves.
        if let Err(err) = traces.shutdown_with_timeout(LAST_SEND_TIMEOUT) {
            tracing::warn!(error = %err, "the last traces were not sent");
        }
        if let Err(err) = logs.shutdown_with_timeout(LAST_SEND_TIMEOUT) {
            tracing::warn!(error = %err, "the last logs were not sent");
        }
    }
}

/// The span of a request; none for the platform's health checks.
pub fn request_span(request: &Request) -> Span {
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unknown", MatchedPath::as_str);
    if matches!(route, "/healthz" | "/readyz") {
        return Span::none();
    }
    let method = request.method().as_str();
    tracing::info_span!(
        "request",
        otel.name = format!("{method} {route}"),
        otel.kind = "server",
        otel.status_code = Empty,
        http.request.method = method,
        http.route = route,
        http.response.status_code = Empty,
    )
}

pub fn on_response(response: &Response, _: Duration, span: &Span) {
    let status = response.status();
    span.record("http.response.status_code", status.as_u16());
    if status.is_server_error() {
        span.record("otel.status_code", "ERROR");
    }
}
