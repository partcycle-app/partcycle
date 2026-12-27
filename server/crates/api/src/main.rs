use anyhow::Context;
use api::{
    AppParts, AppState, MIGRATOR, check_postgres_version, config::Config, connect, idle, jobs,
    mail::Mailer, routes, telemetry,
};
use axum::middleware::from_fn_with_state;
use riverqueue::RunHandle;
use sqlx::postgres::PgPoolOptions;
use std::{net::SocketAddr, time::Duration};
use tokio::sync::oneshot;
use tower_http::trace::TraceLayer;

fn main() -> anyhow::Result<()> {
    // Outlives the runtime, so that the last logs are sent as well.
    let telemetry = telemetry::init()?;
    let result = run();
    if let Err(err) = &result {
        tracing::error!(error = format!("{err:#}"), "the app stopped with an error");
    }
    telemetry.shutdown();
    result
}

#[tokio::main]
async fn run() -> anyhow::Result<()> {
    let config = Config::from_env()?;

    // Three attempts of 5 s stay within the grace period of the health check
    // in fly.toml.
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5));
    let db = connect(pool, &config.database_url)
        .await
        .context("failed to connect to database")?;

    check_postgres_version(&db).await?;

    MIGRATOR
        .run(&db)
        .await
        .context("failed to run migrations")?;
    jobs::migrate(&db)
        .await
        .context("failed to run job queue migrations")?;

    let spool_dir = &config.imports.spool_dir;
    std::fs::create_dir_all(spool_dir)
        .with_context(|| format!("failed to create spool dir {}", spool_dir.display()))?;

    let mailer = if let Some(url) = &config.smtp_url {
        Mailer::smtp(url, &config.mail_from)?
    } else {
        tracing::warn!("emails are written to the log, not sent (LOG_EMAILS)");
        Mailer::Log
    };

    if config.allowed_emails.is_none() {
        tracing::info!("anyone can sign up (no ALLOWED_EMAILS)");
    }

    let state = AppState::new(AppParts {
        db: db.clone(),
        mailer,
        cookie_secure: config.cookie_secure,
        client_ip_header: config.client_ip_header,
        allowed_emails: config.allowed_emails,
        imports: config.imports,
        integrations: config.integrations,
        web_url: config.web_url,
        api_url: config.api_url,
        reminder_check_every: config.reminder_check_every,
    })
    .context("failed to set up jobs")?;
    let job_runner = state.jobs.start().context("failed to start job workers")?;
    let activity = idle::Activity::new();
    let app = routes::router(state)
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(telemetry::request_span)
                .on_response(telemetry::on_response),
        )
        .layer(from_fn_with_state(activity.clone(), idle::track));

    let listener = tokio::net::TcpListener::bind(config.listen_addr)
        .await
        .with_context(|| format!("failed to bind {}", config.listen_addr))?;
    tracing::info!(addr = %config.listen_addr, "listening");

    let app = app.into_make_service_with_connect_info::<SocketAddr>();
    let (stopping, stop_requested) = oneshot::channel();
    let server = tokio::spawn(
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                tokio::select! {
                    () = shutdown_signal() => {},
                    () = idle_exit(&db, &activity, config.idle_exit) => {},
                }
                stopping.send(()).ok();
            })
            .into_future(),
    );
    // Also returns when the server ends without having been asked to.
    stop_requested.await.ok();

    // At the same time, so that a slow upload cannot use up the time that the
    // jobs have before the platform kills the app.
    let (requests, jobs) = tokio::join!(
        tokio::time::timeout(config.job_stop_timeout, server),
        stop_jobs(job_runner, config.job_stop_timeout),
    );
    jobs?;
    if let Ok(result) = requests {
        result??;
    } else {
        tracing::warn!("requests still running, closing their connections");
    }

    Ok(())
}

/// Running jobs get a moment to finish. Then they are cancelled: those that
/// stop on cancellation are handed out again right away, without using up an
/// attempt; the others are aborted and retried. Without this, the platform
/// kills the app mid-job and River only rescues the job once it has been
/// `running` for `jobs::RESCUE_AFTER`.
async fn stop_jobs(mut runner: RunHandle, finish_within: Duration) -> anyhow::Result<()> {
    if let Ok(result) = tokio::time::timeout(finish_within, runner.stop()).await {
        result?;
    } else {
        tracing::warn!("jobs still running, cancelling them");
        runner.stop_and_cancel().await?;
    }
    Ok(())
}

/// Returns when nobody needed the app for `idle`; never if that is unset.
async fn idle_exit(db: &sqlx::PgPool, activity: &idle::Activity, idle: Option<Duration>) {
    match idle {
        Some(idle) => {
            idle::wait(db, activity, idle).await;
            tracing::info!("nobody needs the app, shutting down");
        }
        None => std::future::pending().await,
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutting down");
}
