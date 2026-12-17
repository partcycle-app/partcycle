//! Background jobs, on River (`riverqueue`): jobs live in Postgres, are
//! inserted in the same transaction as the data they belong to and survive
//! restarts. Every app machine works the queues; there is no separate
//! worker service.

use std::sync::Arc;

use riverqueue::{
    Client, QueueConfig, Workers,
    migrate::PostgresMigrator,
    periodic::{IntervalSchedule, PeriodicJob, PeriodicJobOpts},
};
use sqlx::PgPool;

use crate::{
    config::ImportConfig,
    integrations::{Integrations, sync},
    mail::Mailer,
    notifications, reminders, strava_imports,
};

/// Queue of the import jobs. Its worker count caps how many imports run at
/// once on one machine.
pub const IMPORT_QUEUE: &str = "imports";

/// Creates or updates River's own tables (`river_job`, ...). River tracks
/// its schema version itself, apart from our migrations.
pub async fn migrate(db: &PgPool) -> Result<(), riverqueue::migrate::Error> {
    PostgresMigrator::new(db.clone()).migrate_up().await?;
    Ok(())
}

/// The job client with every worker. Insert jobs through it; call
/// [`Client::start`] to also work them.
pub fn client(
    db: PgPool,
    imports: Arc<ImportConfig>,
    integrations: Arc<Integrations>,
    mailer: Mailer,
) -> Result<Client, riverqueue::Error> {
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
            vec![notifications::EmailTransport::new(mailer).into()],
        ),
    })?;
    Client::builder(db)
        .workers(workers)
        .queue(IMPORT_QUEUE, QueueConfig::new(imports.workers))
        .queue(sync::QUEUE, QueueConfig::new(4))
        .queue(reminders::QUEUE, QueueConfig::new(1))
        .queue(notifications::QUEUE, QueueConfig::new(4))
        .periodic_job(PeriodicJob::with_options(
            IntervalSchedule::new(std::time::Duration::from_secs(60 * 60))?,
            || sync::SyncDue {},
            PeriodicJobOpts::new()
                .with_id("integration_sync_due")
                .with_run_on_start(true),
        ))
        .periodic_job(PeriodicJob::with_options(
            IntervalSchedule::new(reminders::CHECK_EVERY)?,
            || reminders::ServiceReminders {},
            PeriodicJobOpts::new()
                .with_id("service_reminders")
                .with_run_on_start(true),
        ))
        .build()
}
