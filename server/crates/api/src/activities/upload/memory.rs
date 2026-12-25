//! Memory for uploaded files, shared by all users.

use std::{sync::Arc, time::Duration};

use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore},
    time::timeout,
};

/// What one permit stands for. Coarse, as semaphores count in `u32`.
const UNIT: u64 = 1024;

/// Bounds the memory that uploads take on this machine: the files of a batch
/// stay in memory until they are parsed.
#[derive(Clone)]
pub struct UploadMemory {
    free: Arc<Semaphore>,
    total: u32,
}

/// Memory set aside for one upload; free again once it is dropped.
pub(super) struct ReservedMemory {
    _permits: OwnedSemaphorePermit,
}

impl UploadMemory {
    pub fn new(bytes: u64) -> Self {
        let total = units(bytes).max(1);
        Self {
            free: Arc::new(Semaphore::new(total as usize)),
            total,
        }
    }

    /// Sets `bytes` aside, waiting up to `wait` for other uploads to finish.
    /// `None` if they did not. An upload bigger than the whole allowance has
    /// to be the only one.
    pub(super) async fn reserve(&self, bytes: u64, wait: Duration) -> Option<ReservedMemory> {
        let permits = units(bytes).min(self.total);
        let permits = self.free.clone().acquire_many_owned(permits);
        Some(ReservedMemory {
            _permits: timeout(wait, permits).await.ok()?.ok()?,
        })
    }
}

fn units(bytes: u64) -> u32 {
    u32::try_from(bytes.div_ceil(UNIT)).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Duration = Duration::from_millis(20);

    #[tokio::test]
    async fn uploads_share_the_memory() {
        let memory = UploadMemory::new(10 * UNIT);
        let first = memory.reserve(6 * UNIT, SHORT).await.unwrap();
        let _second = memory.reserve(4 * UNIT, SHORT).await.unwrap();
        assert!(memory.reserve(1, SHORT).await.is_none());

        // One that waits goes on as soon as there is room.
        let mut third = std::pin::pin!(memory.reserve(5 * UNIT, Duration::from_mins(1)));
        assert!(timeout(SHORT, &mut third).await.is_err());
        drop(first);
        assert!(third.await.is_some());
    }

    #[tokio::test]
    async fn a_big_upload_has_to_be_alone() {
        let memory = UploadMemory::new(UNIT);
        let big = memory.reserve(100 * UNIT, SHORT).await.unwrap();
        assert!(memory.reserve(1, SHORT).await.is_none());
        drop(big);
        assert!(memory.reserve(1, SHORT).await.is_some());
    }
}
