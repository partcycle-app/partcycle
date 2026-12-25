//! How the app stops when the platform asks it to.
#![cfg(unix)]

use std::{net::TcpListener, process::Stdio, time::Duration};

use sqlx::PgPool;
use tokio::{io::AsyncWriteExt, net::TcpStream, process::Command, time::Instant};

const STOP_WITHIN: Duration = Duration::from_secs(2);

#[sqlx::test(migrations = false)]
async fn a_request_that_never_ends_does_not_hold_up_the_shutdown(db: PgPool) {
    let addr = {
        let free = TcpListener::bind("127.0.0.1:0").expect("no free port");
        free.local_addr().expect("no address")
    };
    let mut url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let name = db
        .connect_options()
        .get_database()
        .expect("no database")
        .to_owned();
    url.truncate(url.rfind('/').expect("no path") + 1);
    url.push_str(&name);

    let spool = tempfile::tempdir().expect("no temp dir");
    let mut app = Command::new(env!("CARGO_BIN_EXE_api"))
        .env("DATABASE_URL", url)
        .env("LISTEN_ADDR", addr.to_string())
        .env("LOG_EMAILS", "true")
        .env("WEB_URL", "http://localhost")
        .env("SPOOL_DIR", spool.path())
        .env("JOB_STOP_TIMEOUT_SECS", STOP_WITHIN.as_secs().to_string())
        .stdout(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .expect("the app does not start");

    // An upload that got stuck: the body is announced, but never arrives.
    let mut upload = loop {
        assert_eq!(app.try_wait().expect("no status"), None, "the app ended");
        if let Ok(stream) = TcpStream::connect(addr).await {
            break stream;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    upload
        .write_all(
            b"POST /v1/login-codes HTTP/1.1\r\nhost: localhost\r\n\
              content-type: application/json\r\ncontent-length: 100\r\n\r\n{",
        )
        .await
        .expect("the app does not listen");
    tokio::time::sleep(Duration::from_millis(300)).await;

    let asked = Instant::now();
    let pid = app.id().expect("the app ended").to_string();
    let killed = Command::new("kill")
        .arg(pid)
        .status()
        .await
        .expect("no kill");
    assert!(killed.success());

    let status = tokio::time::timeout(Duration::from_secs(15), app.wait())
        .await
        .expect("the app still runs")
        .expect("no status");
    assert!(status.success(), "{status}");
    // It did wait for the request, but no longer than it may.
    assert!(asked.elapsed() >= STOP_WITHIN, "{:?}", asked.elapsed());
}
