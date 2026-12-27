//! Where uploaded exports wait to be read: the spool folder, or a bucket if
//! one is configured. A bucket lets several app machines share them, also
//! while a deployment replaces one machine by another.

use std::{
    io::Write,
    path::{Path, PathBuf},
};

use axum::body::Bytes;
use tempfile::{NamedTempFile, TempPath};
use uuid::Uuid;

use super::{bucket::BucketUpload, spool};
use crate::{config::ImportConfig, error::ApiError};

/// An export on its way in. It is deleted on drop unless
/// [`finished`](Self::finish).
pub(super) enum Upload {
    Folder { file: NamedTempFile, path: PathBuf },
    Bucket(BucketUpload),
}

impl Upload {
    /// Starts storing the export of import `id`, which may take up to `size`
    /// bytes. `503 import_storage_full` if there is no room for it.
    pub(super) async fn begin(
        config: &ImportConfig,
        id: Uuid,
        size: u64,
    ) -> Result<Self, ApiError> {
        let max_bytes = config.max_spool_bytes;
        if let Some(bucket) = &config.bucket {
            return Ok(Self::Bucket(bucket.upload(id, size, max_bytes).await?));
        }
        let dir = config.spool_dir.clone();
        let path = spool::spool_path(&dir, id);
        let file =
            tokio::task::spawn_blocking(move || spool::reserve(&dir, size, max_bytes)).await??;
        Ok(Self::Folder { file, path })
    }

    pub(super) async fn write(self, chunk: Bytes) -> Result<Self, ApiError> {
        match self {
            Self::Folder { mut file, path } => {
                tokio::task::spawn_blocking(move || {
                    file.write_all(&chunk).map_err(spool::write_error)?;
                    Ok(Self::Folder { file, path })
                })
                .await?
            }
            Self::Bucket(mut upload) => {
                upload.write(chunk).await?;
                Ok(Self::Bucket(upload))
            }
        }
    }

    /// Makes the export, now with all its `size` bytes, available to
    /// [`fetch`].
    pub(super) async fn finish(self, size: u64) -> Result<(), ApiError> {
        match self {
            Self::Folder { file, path } => {
                // The form around the file was reserved as well.
                file.as_file().set_len(size)?;
                file.persist(&path).map_err(|err| err.error)?;
            }
            Self::Bucket(upload) => upload.finish().await?,
        }
        Ok(())
    }
}

/// An export on this machine, ready to be read.
pub(super) enum LocalExport {
    Spooled(PathBuf),
    /// A copy from the bucket, deleted on drop.
    Copy(TempPath),
}

impl LocalExport {
    pub(super) fn path(&self) -> &Path {
        match self {
            Self::Spooled(path) => path,
            Self::Copy(path) => path,
        }
    }
}

/// Gets the export of import `id`; `None` if it is gone. Reading jumps around
/// in the file and opens it once per core, so one in a bucket is copied to
/// the spool folder first.
pub(super) async fn fetch(config: &ImportConfig, id: Uuid) -> anyhow::Result<Option<LocalExport>> {
    if let Some(bucket) = &config.bucket {
        let copy = bucket.download(id, &config.spool_dir).await?;
        Ok(copy.map(LocalExport::Copy))
    } else {
        let path = spool::spool_path(&config.spool_dir, id);
        Ok(path.exists().then_some(LocalExport::Spooled(path)))
    }
}

/// Deletes the export of import `id`; it may be gone already. If that fails,
/// [`clean`] deletes it later.
pub(crate) async fn remove(config: &ImportConfig, id: Uuid) {
    match &config.bucket {
        Some(bucket) => bucket.remove(id).await,
        None => spool::remove_spooled(&spool::spool_path(&config.spool_dir, id)),
    }
}

/// Deletes exports older than a day: left over from crashes, their imports
/// have expired anyway.
pub(crate) async fn clean(config: &ImportConfig) {
    spool::clean_spool(&config.spool_dir);
    if let Some(bucket) = &config.bucket {
        bucket.clean().await;
    }
}
