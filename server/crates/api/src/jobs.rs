//! Background jobs, on River (`riverqueue`): jobs live in Postgres, are
//! inserted in the same transaction as the data they belong to and survive
//! restarts. Every app machine works the queues; there is no separate
//! worker service.

use std::sync::Arc;

use riverqueue::{
    BoxError, Client, ErrorHandler, ErrorHandlerDecision, JobRow, MaintenanceConfig, QueueConfig,
    WorkContext, WorkResult, Workers,
    migrate::PostgresMigrator,
    periodic::{IntervalSchedule, PeriodicJob, PeriodicJobOpts},
};
use sqlx::PgPool;

use crate::{
    cleanup,
    config::ImportConfig,
    integrations::{Integrations, sync},
    mail::Mailer,
    maintenance::reminders,
    notifications, strava_imports,
};

/// Queue of the import jobs. Its worker count caps how many imports run at
/// once on one machine.
pub const IMPORT_QUEUE: &str = "imports";

/// Age at which a `running` job counts as lost with its machine.
pub const RESCUE_AFTER: std::time::Duration = std::time::Duration::from_mins(35);

/// Creates or updates River's own tables (`river_job`, ...). River tracks
/// its schema version itself, apart from our migrations.
pub async fn migrate(db: &PgPool) -> Result<(), riverqueue::migrate::Error> {
    PostgresMigrator::new(db.clone()).migrate_up().await?;
    Ok(())
}

/// What the workers need.
pub struct JobParts {
    pub db: PgPool,
    pub imports: Arc<ImportConfig>,
    pub integrations: Arc<Integrations>,
    pub mailer: Mailer,
    /// Where the web app runs, for links in emails.
    pub web_url: Option<String>,
    /// Where the API runs, for links that mail apps call.
    pub api_url: Option<String>,
    /// How often service rules are checked for reminders.
    pub reminder_check_every: std::time::Duration,
}

/// The job client with every worker. Insert jobs through it; call
/// [`Client::start`] to also work them.
pub fn client(parts: JobParts) -> Result<Client, riverqueue::Error> {
    let JobParts {
        db,
        imports,
        integrations,
        mailer,
        web_url,
        api_url,
        reminder_check_every,
    } = parts;
    let mut workers = Workers::new();
    workers.add(strava_imports::ReadExportWorker {
        db: db.clone(),
        config: imports.clone(),
    })?;
    workers.add(sync::SyncWorker {
        db: db.clone(),
        integrations,
    })?;
    workers.add(sync::SyncDueWorker { db: db.clone() })?;
    workers.add(reminders::ReminderWorker { db: db.clone() })?;
    workers.add(notifications::DeliverWorker {
        notifier: notifications::Notifier::new(
            db.clone(),
            vec![
                notifications::EmailTransport::new(mailer)
                    .with_web_url(web_url)
                    .with_api_url(api_url)
                    .into(),
            ],
        ),
    })?;
    workers.add(crate::resurface::ResurfaceWorker { db: db.clone() })?;
    workers.add(cleanup::CleanupWorker {
        db: db.clone(),
        imports: imports.clone(),
    })?;
    Client::builder(db)
        .workers(workers)
        .error_handler(LogFailures)
        // Jobs running when the app died stay `running` until rescued and
        // retried. Shortly above the longest job timeout (Strava export:
        // 30 min), so a crashed import does not wait an hour.
        .maintenance(MaintenanceConfig::default().with_rescue_after(RESCUE_AFTER))
        .queue(IMPORT_QUEUE, QueueConfig::new(imports.workers))
        .queue(sync::QUEUE, QueueConfig::new(4))
        .queue(reminders::QUEUE, QueueConfig::new(1))
        .queue(notifications::QUEUE, QueueConfig::new(4))
        .periodic_job(PeriodicJob::with_options(
            IntervalSchedule::new(std::time::Duration::from_hours(1))?,
            || sync::SyncDue {},
            PeriodicJobOpts::new()
                .with_id("integration_sync_due")
                .with_run_on_start(true),
        ))
        .queue(cleanup::QUEUE, QueueConfig::new(1))
        .periodic_job(PeriodicJob::with_options(
            IntervalSchedule::new(cleanup::EVERY)?,
            || cleanup::Cleanup {},
            PeriodicJobOpts::new()
                .with_id("cleanup")
                .with_run_on_start(true),
        ))
        .periodic_job(PeriodicJob::with_options(
            IntervalSchedule::new(reminder_check_every)?,
            || reminders::ServiceReminders {},
            PeriodicJobOpts::new()
                .with_id("service_reminders")
                .with_run_on_start(true),
        ))
        .build()
}

/// Failed jobs are only stored with the job otherwise, where nobody looks.
struct LogFailures;

impl ErrorHandler for LogFailures {
    fn handle_error(
        &self,
        _: &WorkContext,
        job: &JobRow,
        result: &WorkResult,
    ) -> impl Future<Output = Result<ErrorHandlerDecision, BoxError>> + Send {
        let error = match result {
            WorkResult::Failed(err) => err.to_string(),
            WorkResult::Panicked(err) => err.to_string(),
            _ => "aborted".to_owned(),
        };
        let (attempt, max_attempts) = (job.attempt, job.max_attempts);
        tracing::error!(kind = %job.kind, attempt, max_attempts, error, "job failed");
        std::future::ready(Ok(ErrorHandlerDecision::Continue))
    }
}
