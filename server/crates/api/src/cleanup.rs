//! Deleting what has expired: login codes, sessions and Strava imports that
//! were never applied, with what is left of their files.

use std::sync::Arc;

use riverqueue::{Job, JobArgs, WorkContext, WorkOutcome, Worker, WorkerTimeout};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::{auth, config::ImportConfig, strava_imports};

/// Queue of the cleanup job.
pub const QUEUE: &str = "cleanup";

/// How often expired data is deleted.
pub const EVERY: std::time::Duration = std::time::Duration::from_hours(1);

/// Job: delete what has expired.
#[derive(Debug, Clone, Serialize, Deserialize, JobArgs)]
#[river(kind = "cleanup", queue = "cleanup", max_attempts = 3)]
pub struct Cleanup {}

pub struct CleanupWorker {
    pub db: PgPool,
    pub imports: Arc<ImportConfig>,
}

impl Worker<Cleanup> for CleanupWorker {
    type Error = sqlx::Error;

    fn timeout(&self, _job: &Job<Cleanup>) -> WorkerTimeout {
        WorkerTimeout::After(std::time::Duration::from_mins(5))
    }

    async fn work(&self, _: WorkContext, _: Job<Cleanup>) -> Result<WorkOutcome, sqlx::Error> {
        clean_up(&self.db).await?;
        strava_imports::clean(&self.imports).await;
        Ok(WorkOutcome::Complete)
    }
}

/// Deletes everything that has expired by now.
pub async fn clean_up(db: &PgPool) -> sqlx::Result<()> {
    let codes = auth::delete_old_codes(db).await?;
    let sessions = auth::delete_expired_sessions(db).await?;
    let imports = strava_imports::delete_expired(db).await?;
    if codes + sessions + imports > 0 {
        tracing::info!(codes, sessions, imports, "expired data deleted");
    }
    Ok(())
}
