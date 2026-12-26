//! How the app stops when the platform asks it to.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use std::time::Duration;

use common::process::App;
use sqlx::PgPool;
use tokio::{io::AsyncWriteExt, time::Instant};

const STOP_WITHIN: Duration = Duration::from_secs(2);

#[sqlx::test(migrations = false)]
async fn a_request_that_never_ends_does_not_hold_up_the_shutdown(db: PgPool) {
    let mut app = App::start(
        &db,
        &[("JOB_STOP_TIMEOUT_SECS", &STOP_WITHIN.as_secs().to_string())],
    )
    .await;

    // An upload that got stuck: the body is announced, but never arrives.
    let mut upload = app.connect().await;
    upload
        .write_all(
            b"POST /v1/login-codes HTTP/1.1\r\nhost: localhost\r\n\
              content-type: application/json\r\ncontent-length: 100\r\n\r\n{",
        )
        .await
        .expect("the app does not listen");
    tokio::time::sleep(Duration::from_millis(300)).await;

    let asked = Instant::now();
    let status = app.stop().await;
    assert!(status.success(), "{status}");
    // It did wait for the request, but no longer than it may.
    assert!(asked.elapsed() >= STOP_WITHIN, "{:?}", asked.elapsed());
}
