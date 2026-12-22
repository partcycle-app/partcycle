//! The folder where uploaded exports wait to be read.

use std::path::{Path, PathBuf};

use uuid::Uuid;

/// Where the export of import `id` waits to be read.
pub(super) fn spool_path(dir: &Path, id: Uuid) -> PathBuf {
    dir.join(format!("strava-{id}.zip"))
}

/// Whether the folder holds less than `max_bytes`, uploads in progress
/// included. Removes leftovers first if it does not.
pub(super) fn has_room(dir: &Path, max_bytes: u64) -> bool {
    if used(dir) < max_bytes {
        return true;
    }
    clean_spool(dir);
    used(dir) < max_bytes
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
