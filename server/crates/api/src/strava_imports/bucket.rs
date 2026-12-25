//! Exports in a bucket with an S3 API, e.g. Cloudflare R2.

use std::{
    fmt,
    io::Write,
    path::Path,
    time::{Duration, SystemTime},
};

use axum::{body::Bytes, http::StatusCode};
use object_store::{
    ObjectMeta, ObjectStore, ObjectStoreExt, WriteMultipart,
    aws::{AmazonS3, AmazonS3Builder},
    path::Path as Key,
};
use tempfile::{NamedTempFile, TempPath};
use uuid::Uuid;

use crate::error::ApiError;

/// Uploads go out in parts of this size, held in memory until they arrived.
/// S3 takes at most 10,000 parts, so this allows for 78 GiB.
const PART: usize = 8 * 1024 * 1024;

/// Parts of one upload on their way at the same time.
const PARTS_AT_ONCE: usize = 2;

/// Downloads come in ranges of this size, each retried by itself.
const RANGE: u64 = 16 * 1024 * 1024;

/// All exports are stored under this prefix, so the bucket can be shared.
const PREFIX: &str = "strava-exports";

/// A bucket for uploaded exports.
#[derive(Clone)]
pub struct Bucket(AmazonS3);

impl fmt::Debug for Bucket {
    /// Without the credentials.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Bucket({})", self.0)
    }
}

impl Bucket {
    /// The bucket `name` at `endpoint`, the address of the S3 API without the
    /// bucket. Plain HTTP works too, for tests and storage on the same
    /// machine.
    pub fn new(
        name: &str,
        endpoint: &str,
        region: &str,
        access_key_id: &str,
        secret_access_key: &str,
    ) -> anyhow::Result<Self> {
        let endpoint = endpoint.trim().trim_end_matches('/');
        let store = AmazonS3Builder::new()
            .with_bucket_name(name)
            .with_endpoint(endpoint)
            .with_allow_http(endpoint.starts_with("http://"))
            .with_region(region)
            .with_access_key_id(access_key_id)
            .with_secret_access_key(secret_access_key)
            // We never delete many at once, and not every provider can.
            .with_disable_bulk_delete(true)
            .build()?;
        Ok(Self(store))
    }

    /// Starts an upload of up to `size` bytes, or `import_storage_full` if
    /// the bucket would then hold more than `max_bytes`. Uploads in progress
    /// do not count: this limits the bill, no disk can fill up.
    pub(super) async fn upload(
        &self,
        id: Uuid,
        size: u64,
        max_bytes: u64,
    ) -> Result<BucketUpload, ApiError> {
        if self.used().await? + size > max_bytes {
            self.clean().await;
            if self.used().await? + size > max_bytes {
                return Err(ApiError::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "import_storage_full",
                ));
            }
        }
        let upload = self
            .0
            .put_multipart(&key(id))
            .await
            .map_err(storage_error)?;
        Ok(BucketUpload(Some(WriteMultipart::new_with_chunk_size(
            upload, PART,
        ))))
    }

    /// Copies an export into a temporary file in `dir`; `None` if it is not
    /// there.
    pub(super) async fn download(&self, id: Uuid, dir: &Path) -> anyhow::Result<Option<TempPath>> {
        let key = key(id);
        let size = match self.0.head(&key).await {
            Ok(meta) => meta.size,
            Err(object_store::Error::NotFound { .. }) => return Ok(None),
            Err(err) => return Err(err.into()),
        };
        let mut file = NamedTempFile::new_in(dir)?;
        let mut start = 0;
        while start < size {
            let end = size.min(start + RANGE);
            let bytes = self.0.get_range(&key, start..end).await?;
            file = tokio::task::spawn_blocking(move || {
                file.write_all(&bytes)?;
                std::io::Result::Ok(file)
            })
            .await??;
            start = end;
        }
        Ok(Some(file.into_temp_path()))
    }

    /// Deletes an export; it may be gone already.
    pub(super) async fn remove(&self, id: Uuid) {
        self.delete(&key(id)).await;
    }

    /// Deletes exports older than a day.
    pub(super) async fn clean(&self) {
        let stored = match self.stored().await {
            Ok(stored) => stored,
            Err(err) => {
                tracing::warn!(error = %err, "looking for old exports in the bucket failed");
                return;
            }
        };
        let Some(yesterday) = SystemTime::now().checked_sub(Duration::from_hours(24)) else {
            return;
        };
        for export in stored {
            if SystemTime::from(export.last_modified) < yesterday {
                self.delete(&export.location).await;
            }
        }
    }

    async fn delete(&self, key: &Key) {
        match self.0.delete(key).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => {}
            Err(err) => {
                tracing::warn!(error = %err, %key, "removing an export from the bucket failed");
            }
        }
    }

    /// Bytes of the exports in the bucket.
    async fn used(&self) -> Result<u64, ApiError> {
        let stored = self.stored().await.map_err(storage_error)?;
        Ok(stored.iter().map(|export| export.size).sum())
    }

    async fn stored(&self) -> object_store::Result<Vec<ObjectMeta>> {
        let list = self.0.list_with_delimiter(Some(&Key::from(PREFIX))).await?;
        Ok(list.objects)
    }
}

fn key(id: Uuid) -> Key {
    Key::from(format!("{PREFIX}/{id}.zip"))
}

fn storage_error(err: object_store::Error) -> ApiError {
    ApiError::Internal(anyhow::Error::new(err).context("the bucket for exports failed"))
}

/// An upload in parts. The bucket drops the parts unless the upload is
/// finished: S3 would keep them, invisible, and charge for them.
pub(super) struct BucketUpload(Option<WriteMultipart>);

impl BucketUpload {
    pub(super) async fn write(&mut self, chunk: Bytes) -> Result<(), ApiError> {
        if let Some(upload) = &mut self.0 {
            upload
                .wait_for_capacity(PARTS_AT_ONCE)
                .await
                .map_err(storage_error)?;
            // Copies into the part: small chunks would else keep the larger
            // buffers they were cut from in memory.
            upload.write(&chunk);
        }
        Ok(())
    }

    pub(super) async fn finish(mut self) -> Result<(), ApiError> {
        if let Some(upload) = self.0.take() {
            upload.finish().await.map_err(storage_error)?;
        }
        Ok(())
    }
}

impl Drop for BucketUpload {
    fn drop(&mut self) {
        let Some(upload) = self.0.take() else {
            return;
        };
        tokio::spawn(async move {
            if let Err(err) = upload.abort().await {
                tracing::warn!(error = %err, "dropping an unfinished export upload failed");
            }
        });
    }
}
