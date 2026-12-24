//! The folder where uploaded exports wait to be read.

use std::{
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use axum::http::StatusCode;
use tempfile::NamedTempFile;
use uuid::Uuid;

use crate::error::ApiError;

/// Where the export of import `id` waits to be read.
pub(super) fn spool_path(dir: &Path, id: Uuid) -> PathBuf {
    dir.join(format!("strava-{id}.zip"))
}

/// A new file in the folder with room for `size` bytes, or
/// `import_storage_full` if the folder would then hold more than `max_bytes`.
///
/// The file has its full length from the start, so that uploads in progress
/// count with all they will need. That takes no disk space yet. It is deleted
/// on drop.
pub(super) fn reserve(dir: &Path, size: u64, max_bytes: u64) -> Result<NamedTempFile, ApiError> {
    let file = NamedTempFile::new_in(dir).map_err(write_error)?;
    file.as_file().set_len(size).map_err(write_error)?;
    // Counted with the new file in place: of two uploads that start at once,
    // both may be refused, but never too many let in.
    if used(dir) > max_bytes {
        clean_spool(dir);
        if used(dir) > max_bytes {
            return Err(storage_full());
        }
    }
    Ok(file)
}

/// The error for a failed write: a full disk is `import_storage_full` too,
/// as something else may fill it.
pub(super) fn write_error(err: io::Error) -> ApiError {
    match err.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => {
            tracing::error!(error = %err, "no disk space left for uploaded exports");
            storage_full()
        }
        _ => err.into(),
    }
}

fn storage_full() -> ApiError {
    ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "import_storage_full")
}

/// Bytes in the folder. Read from the disk, so it is right after a crash and
/// with several app machines on a shared volume. There are few files: one
/// per user who is importing.
fn used(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| Some(entry.metadata().ok()?.len()))
        .sum()
}

/// Deletes a spooled export; it may be gone already.
pub(super) fn remove_spooled(path: &Path) {
    if let Err(err) = std::fs::remove_file(path)
        && err.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(error = %err, path = %path.display(), "removing a spooled export failed");
    }
}

/// Removes spooled files older than a day: left over from crashes, their
/// imports have expired anyway.
pub(super) fn clean_spool(dir: &Path) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn is_storage_full(err: &ApiError) -> bool {
        matches!(
            err,
            ApiError::Client {
                code: "import_storage_full",
                ..
            }
        )
    }

    #[test]
    fn uploads_count_with_their_full_size() {
        let dir = tempfile::tempdir().unwrap();
        let first = reserve(dir.path(), 60, 100).unwrap();
        assert!(is_storage_full(&reserve(dir.path(), 41, 100).unwrap_err()));
        let second = reserve(dir.path(), 40, 100).unwrap();
        assert_eq!(used(dir.path()), 100);
        drop((first, second));
        assert_eq!(used(dir.path()), 0);
    }

    #[test]
    fn a_full_disk_is_no_internal_error() {
        assert!(is_storage_full(&write_error(ErrorKind::StorageFull.into())));
        assert!(!is_storage_full(&write_error(
            ErrorKind::PermissionDenied.into()
        )));
    }
}
