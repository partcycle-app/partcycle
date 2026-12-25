//! Lets the app end itself when nobody uses it (`IDLE_EXIT_SECS`), for
//! platforms that start it again with the next request. The platform cannot
//! judge that itself: it sees requests, but not background jobs.
//!
//! While the app runs, its job queue asks the database for work every second,
//! which also keeps a database awake that would otherwise sleep.

use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use sqlx::PgPool;
use tokio::time::Instant;

/// How often to look again while requests or jobs still run.
const LOOK_AGAIN: Duration = Duration::from_secs(5);

/// When the app was last of use to somebody.
#[derive(Debug, Clone)]
pub struct Activity(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    /// Requests being answered, uploads included.
    running: AtomicUsize,
    last_used: Mutex<Instant>,
}

/// Counts a request as running until dropped, also when it is cancelled.
struct Running<'a>(&'a Inner);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.running.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Activity {
    /// Starting the app counts as a use.
    #[expect(clippy::new_without_default, reason = "it depends on the time")]
    pub fn new() -> Self {
        Self(Arc::new(Inner {
            running: AtomicUsize::new(0),
            last_used: Mutex::new(Instant::now()),
        }))
    }

    fn begin(&self) -> Running<'_> {
        self.0.running.fetch_add(1, Ordering::SeqCst);
        Running(&self.0)
    }

    fn used(&self) {
        *self
            .0
            .last_used
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Instant::now();
    }

    fn is_running(&self) -> bool {
        self.0.running.load(Ordering::SeqCst) > 0
    }

    fn last_used(&self) -> Instant {
        *self
            .0
            .last_used
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// Middleware that notes requests. Only successful ones prolong the app's
/// life: scanners that try random addresses must not keep it awake. Neither
/// do health checks.
pub async fn track(State(activity): State<Activity>, req: Request, next: Next) -> Response {
    let check = matches!(req.uri().path(), "/healthz" | "/readyz");
    let running = activity.begin();
    let res = next.run(req).await;
    if !check && !res.status().is_client_error() && !res.status().is_server_error() {
        activity.used();
    }
    drop(running);
    res
}

/// Returns once the app was of no use for `idle` and no job needs it.
pub async fn wait(db: &PgPool, activity: &Activity, idle: Duration) {
    loop {
        let until = activity.last_used() + idle;
        if Instant::now() < until {
            tokio::time::sleep_until(until).await;
        } else if activity.is_running() || jobs_wait(db, idle).await {
            tokio::time::sleep(LOOK_AGAIN.min(idle)).await;
        } else {
            return;
        }
    }
}

/// Whether a job runs or is due within `soon`. Later ones wait for the next
/// start. If the database does not answer, the app stays.
async fn jobs_wait(db: &PgPool, soon: Duration) -> bool {
    let found = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT FROM river_job
             WHERE state IN ('running', 'available', 'pending')
                OR (state IN ('scheduled', 'retryable')
                    AND scheduled_at < now() + make_interval(secs => $1))
         )",
    )
    .bind(soon.as_secs_f64())
    .fetch_one(db)
    .await;
    found.unwrap_or_else(|err| {
        tracing::warn!(error = %err, "cannot tell whether jobs wait");
        true
    })
}
