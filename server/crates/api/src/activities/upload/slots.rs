//! One upload at a time per user.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError, Weak},
};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

/// Lets each user upload one batch of files at a time on this machine, since
/// a batch takes memory or disk space until it is dealt with.
#[derive(Clone, Default)]
pub struct UploadSlots(Arc<Mutex<HashMap<Uuid, Weak<Semaphore>>>>);

/// A user's turn; the next upload starts once it is dropped.
pub(crate) struct UploadSlot {
    _permit: OwnedSemaphorePermit,
}

impl UploadSlots {
    /// Waits until the user has no other upload running. Call it before
    /// reading the files.
    pub(super) async fn wait(&self, user_id: Uuid) -> anyhow::Result<UploadSlot> {
        Ok(UploadSlot {
            _permit: self.of(user_id).acquire_owned().await?,
        })
    }

    /// `None` if the user has another upload running.
    pub(crate) fn try_take(&self, user_id: Uuid) -> Option<UploadSlot> {
        Some(UploadSlot {
            _permit: self.of(user_id).try_acquire_owned().ok()?,
        })
    }

    fn of(&self, user_id: Uuid) -> Arc<Semaphore> {
        let mut users = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // Uploads and those waiting keep their semaphore alive.
        users.retain(|_, slot| slot.strong_count() > 0);
        if let Some(slot) = users.get(&user_id).and_then(Weak::upgrade) {
            slot
        } else {
            let slot = Arc::new(Semaphore::new(1));
            users.insert(user_id, Arc::downgrade(&slot));
            slot
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::timeout;

    use super::*;

    #[tokio::test]
    async fn one_at_a_time_per_user() {
        let slots = UploadSlots::default();
        let (a, b) = (Uuid::now_v7(), Uuid::now_v7());
        let first = slots.wait(a).await.unwrap();
        let _other_user = slots.wait(b).await.unwrap();
        let mut second = std::pin::pin!(slots.wait(a));
        assert!(
            timeout(Duration::from_millis(20), &mut second)
                .await
                .is_err()
        );
        assert!(slots.try_take(a).is_none());
        drop(first);
        let second = second.await.unwrap();
        drop(second);
        drop(slots.wait(b));
        slots.wait(a).await.unwrap();
        assert_eq!(slots.0.lock().unwrap().len(), 2);
    }
}
