//! Reading a spooled export in the background.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering},
};

use import::strava;
use riverqueue::{
    BoxError, Job, JobArgs, WorkCancelled, WorkContext, WorkOutcome, Worker, WorkerTimeout,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::store;
use crate::{
    config::ImportConfig,
    notifications::{
        Notification, Notifier,
        import_finished::{ImportFinished, ImportOutcome, ImportSource},
    },
};

/// Where the export of import `id` waits to be read.
pub(super) fn spool_path(dir: &Path, id: Uuid) -> PathBuf {
    dir.join(format!("strava-{id}.zip"))
}

/// Job: read the spooled export of a Strava import.
#[derive(Debug, Clone, Serialize, Deserialize, JobArgs)]
#[river(kind = "read_strava_export", queue = "imports", max_attempts = 3)]
pub struct ReadExport {
    pub import_id: Uuid,
}

/// Works [`ReadExport`] jobs: parses the export on all cores, writes the
/// progress to the import row about once a second, stores the result and
/// deletes the spooled file.
pub struct ReadExportWorker {
    pub db: PgPool,
    pub config: Arc<ImportConfig>,
}

/// How long reading one export may take. Generous: a big export on a small
/// machine takes minutes.
const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_mins(30);

impl Worker<ReadExport> for ReadExportWorker {
    type Error = BoxError;

    fn timeout(&self, _job: &Job<ReadExport>) -> WorkerTimeout {
        WorkerTimeout::After(READ_TIMEOUT)
    }

    async fn work(
        &self,
        context: WorkContext,
        job: Job<ReadExport>,
    ) -> Result<WorkOutcome, BoxError> {
        let id = job.args.import_id;
        let jobs = context.client().ok_or("job context without client")?;
        let last = job.row.attempt >= job.row.max_attempts;
        // Attempts that died with the process (rescued by River). If such
        // an attempt was the last one, River discards the job without us
        // and the import would stay `processing` until it expires.
        let crashes: i32 = job
            .row
            .metadata
            .get(riverqueue::METADATA_KEY_RESCUE_COUNT)
            .ok()
            .flatten()
            .unwrap_or(0);
        if last && crashes > 0 {
            // Likely the export itself (memory), so do not try a last time.
            tracing::error!(%id, crashes, "Strava export crashed the reader before; giving up");
            fail(&self.db, jobs, id, "internal").await?;
            remove_spooled(&spool_path(&self.config.spool_dir, id));
            return Ok(WorkOutcome::Complete);
        }
        let result = self.read(id, jobs, &context).await;
        let cancelled = result
            .as_ref()
            .is_err_and(|err| WorkCancelled::is_in_chain(err.as_ref()));
        if result.is_err() && last && !cancelled {
            // River discards the job now: settle the import first.
            fail(&self.db, jobs, id, "internal").await?;
            remove_spooled(&spool_path(&self.config.spool_dir, id));
        }
        result
    }
}

impl ReadExportWorker {
    async fn read(
        &self,
        id: Uuid,
        jobs: &riverqueue::Client,
        context: &WorkContext,
    ) -> Result<WorkOutcome, BoxError> {
        let started = tokio::time::Instant::now();
        let path = spool_path(&self.config.spool_dir, id);
        let exists = store::is_processing(&self.db, id).await?;
        if !exists {
            // Discarded (or expired) meanwhile.
            remove_spooled(&path);
            return Ok(WorkOutcome::Complete);
        }
        if !path.exists() {
            fail(&self.db, jobs, id, "upload_lost").await?;
            return Ok(WorkOutcome::Complete);
        }

        let progress = Arc::new(strava::Progress::default());
        let mut read = tokio::task::spawn_blocking({
            let (path, progress) = (path.clone(), progress.clone());
            move || strava::read_zip(&path, &progress)
        });
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(1));
        let read = loop {
            tokio::select! {
                result = &mut read => break result,
                () = context.cancellation_token().cancelled() => {
                    if started.elapsed() + std::time::Duration::from_secs(1) >= READ_TIMEOUT {
                        // Too big for this machine: another try ends the same.
                        tracing::error!(%id, "reading a Strava export timed out");
                        fail(&self.db, jobs, id, "internal").await?;
                        remove_spooled(&path);
                        return Ok(WorkOutcome::Complete);
                    }
                    // The app is stopping: River hands the job out again
                    // without counting this attempt. The parse thread ends
                    // with the process.
                    return Err(WorkCancelled.into());
                }
                _ = tick.tick() => {
                    store::set_progress(
                        &self.db,
                        id,
                        progress.done.load(Ordering::Relaxed),
                        progress.total.load(Ordering::Relaxed),
                    )
                    .await?;
                }
            }
        };
        match read {
            Ok(Ok(export)) => {
                let mut tx = self.db.begin().await?;
                if let Some(user_id) = store::finish(&mut tx, id, &export).await? {
                    let outcome = ImportOutcome::Ready {
                        bikes: i64::try_from(export.bikes.len()).unwrap_or(i64::MAX),
                        rides: i64::try_from(export.rides.len()).unwrap_or(i64::MAX),
                    };
                    notify(&mut tx, jobs, user_id, id, outcome).await?;
                }
                tx.commit().await?;
            }
            Ok(Err(err)) => fail(&self.db, jobs, id, err.code()).await?,
            Err(err) => {
                tracing::error!(error = ?err, %id, "reading a Strava export panicked");
                fail(&self.db, jobs, id, "internal").await?;
            }
        }
        remove_spooled(&path);
        Ok(WorkOutcome::Complete)
    }
}

fn remove_spooled(path: &Path) {
    if let Err(err) = std::fs::remove_file(path)
        && err.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(error = %err, path = %path.display(), "removing a spooled export failed");
    }
}

/// Removes spooled files older than a day: left over from crashes, their
/// imports have expired anyway.
pub fn clean_spool(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let day = std::time::Duration::from_hours(24);
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|age| age > day));
        if old {
            remove_spooled(&entry.path());
        }
    }
}

/// Marks the import failed with error `code` and tells the user.
async fn fail(db: &PgPool, jobs: &riverqueue::Client, id: Uuid, code: &str) -> anyhow::Result<()> {
    let mut tx = db.begin().await?;
    if let Some(user_id) = store::fail(&mut tx, id, code).await? {
        let outcome = ImportOutcome::Failed {
            error: code.to_owned(),
        };
        notify(&mut tx, jobs, user_id, id, outcome).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Tells the user that reading import `id` ended.
async fn notify(
    tx: &mut Transaction<'_, Postgres>,
    jobs: &riverqueue::Client,
    user_id: Uuid,
    id: Uuid,
    outcome: ImportOutcome,
) -> anyhow::Result<()> {
    let notification = Notification::ImportFinished(ImportFinished {
        import_id: id,
        source: ImportSource::StravaExport,
        outcome,
    });
    Notifier::create(tx, jobs, user_id, &notification).await?;
    Ok(())
}
