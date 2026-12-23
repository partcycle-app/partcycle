use anyhow::Context;
use api::{
    AppParts, AppState, MIGRATOR, check_postgres_version, config::Config, jobs, mail::Mailer,
    routes, strava_imports,
};
use sqlx::postgres::PgPoolOptions;
use std::{net::SocketAddr, time::Duration};
use tower_http::trace::TraceLayer;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env()?;

    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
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
    strava_imports::clean_spool(spool_dir);

    let mailer = if let Some(url) = &config.smtp_url {
        Mailer::smtp(url, &config.mail_from)?
    } else {
        tracing::warn!("emails are written to the log, not sent (LOG_EMAILS)");
        Mailer::Log
    };

    let state = AppState::new(AppParts {
        db,
        mailer,
        cookie_secure: config.cookie_secure,
        client_ip_header: config.client_ip_header,
        imports: config.imports,
        integrations: config.integrations,
        web_url: config.web_url,
        reminder_check_every: config.reminder_check_every,
    })
    .context("failed to set up jobs")?;
    let mut job_runner = state.jobs.start().context("failed to start job workers")?;
    let app = routes::router(state).layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(config.listen_addr)
        .await
        .with_context(|| format!("failed to bind {}", config.listen_addr))?;
    tracing::info!(addr = %config.listen_addr, "listening");

    let app = app.into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    // Running jobs get a moment to finish. Then they are cancelled: those
    // that stop on cancellation are handed out again right away, without
    // using up an attempt; the others are aborted and retried. Without
    // this, the platform kills the app mid-job and River only rescues the
    // job once it has been `running` for jobs::RESCUE_AFTER.
    let stopped = tokio::time::timeout(config.job_stop_timeout, job_runner.stop()).await;
    if let Ok(result) = stopped {
        result?;
    } else {
        tracing::warn!("jobs still running, cancelling them");
        job_runner.stop_and_cancel().await?;
    }

    Ok(())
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
