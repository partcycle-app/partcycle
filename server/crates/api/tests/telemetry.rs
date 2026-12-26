//! What the app sends to an OpenTelemetry backend, and what it does not.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Uri},
    routing::post,
};
use common::process::App;
use sqlx::PgPool;

/// Path, with the dataset from the headers, and body (protobuf, which keeps
/// texts readable) of each batch.
type Received = Arc<Mutex<Vec<(String, Bytes)>>>;

async fn backend() -> (String, Received) {
    let received = Received::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("no free port");
    let url = format!("http://{}", listener.local_addr().expect("no address"));
    let app = Router::new()
        .route(
            "/{*path}",
            post(
                async |State(all): State<Received>, uri: Uri, headers: HeaderMap, body: Bytes| {
                    let dataset = headers["x-dataset"].to_str().expect("no text");
                    assert_eq!(headers["authorization"], "Bearer secret");
                    all.lock()
                        .expect("lock poisoned")
                        .push((format!("{} {dataset}", uri.path()), body));
                },
            ),
        )
        .with_state(received.clone());
    tokio::spawn(axum::serve(listener, app).into_future());
    (url, received)
}

/// All texts sent to `path`.
fn sent(received: &Received, path: &str) -> String {
    received
        .lock()
        .expect("lock poisoned")
        .iter()
        .filter(|(to, _)| to == path)
        .map(|(_, body)| String::from_utf8_lossy(body).into_owned())
        .collect()
}

#[sqlx::test(migrations = false)]
async fn sends_logs_and_traces_without_personal_data(db: PgPool) {
    let (url, received) = backend().await;
    let app = App::start(
        &db,
        &[
            ("OTEL_EXPORTER_OTLP_ENDPOINT", &url),
            (
                "OTEL_EXPORTER_OTLP_LOGS_HEADERS",
                "Authorization=Bearer secret,X-Dataset=the-logs",
            ),
            (
                "OTEL_EXPORTER_OTLP_TRACES_HEADERS",
                "Authorization=Bearer secret,X-Dataset=the-traces",
            ),
            ("OTEL_BSP_SCHEDULE_DELAY", "100"),
        ],
    )
    .await;
    let http = reqwest::Client::builder()
        .tls_backend_preconfigured(api::tls::client_config().expect("no TLS"))
        .build()
        .expect("no client");
    let base = format!("http://{}", app.addr);

    // Writes an email with a code to the app's own log.
    let reply = http
        .post(format!("{base}/v1/login-codes?note=in-the-address"))
        .json(&serde_json::json!({ "email": "rider@example.com" }))
        .send()
        .await
        .expect("no answer");
    assert!(reply.status().is_success(), "{}", reply.status());
    // What the web app reports goes along.
    let reply = http
        .post(format!("{base}/v1/client-errors"))
        .json(&serde_json::json!({
            "name": "TypeError",
            "message": "x is undefined",
            "stack": "at a (app.js:1:2)",
            "page": "/(app)/bikes/[id]",
            "version": "v9.9.9",
        }))
        .send()
        .await
        .expect("no answer");
    assert_eq!(reply.status(), 204);
    http.get(format!("{base}/readyz"))
        .send()
        .await
        .expect("no answer");

    // Without the export that it should read.
    sqlx::query(
        "INSERT INTO river_job (kind, args, max_attempts, queue)
         VALUES ('read_strava_export', '{}', 1, 'imports')",
    )
    .execute(&db)
    .await
    .expect("no job");
    for _ in 0..100 {
        if sent(&received, "/v1/logs the-logs").contains("job failed") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    // Whatever has not been sent yet goes out before the app ends.
    assert!(app.stop().await.success());

    let traces = sent(&received, "/v1/traces the-traces");
    assert!(traces.contains("POST /v1/login-codes"));
    assert!(traces.contains("river_job"));
    assert!(traces.contains("partcycle-api"));
    assert!(!traces.contains("readyz"));
    let logs = sent(&received, "/v1/logs the-logs");
    assert!(logs.contains("listening"));
    assert!(logs.contains("job failed"));
    assert!(logs.contains("shutting down"));
    for reported in [
        "error in the web app",
        "exception.message",
        "x is undefined",
        "at a (app.js:1:2)",
        "/(app)/bikes/[id]",
        "v9.9.9",
    ] {
        assert!(logs.contains(reported), "{reported}");
    }
    for private in [
        "rider@example.com",
        "in-the-address",
        "not sent, LOG_EMAILS is on",
    ] {
        assert!(!traces.contains(private), "{private}");
        assert!(!logs.contains(private), "{private}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_missing_backend_holds_up_nothing(db: PgPool) {
    let nobody = {
        let free = std::net::TcpListener::bind("127.0.0.1:0").expect("no free port");
        format!("http://{}", free.local_addr().expect("no address"))
    };
    let app = App::start(&db, &[("OTEL_EXPORTER_OTLP_ENDPOINT", &nobody)]).await;
    assert!(app.stop().await.success());
}
