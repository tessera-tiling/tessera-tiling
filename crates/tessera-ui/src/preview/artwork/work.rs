// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared resource limits and background work for artwork pictures.

use std::sync::{
    Arc, LazyLock,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc::{self, SyncSender},
};

use super::PREPARED_BYTES_LIMIT;

#[derive(Clone, Debug, Default)]
pub struct PictureCancellation(Arc<AtomicBool>);

impl PictureCancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    pub fn shares_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

type Work = Box<dyn FnOnce() + Send + 'static>;

pub struct PictureQueue {
    sender: SyncSender<Work>,
}

impl PictureQueue {
    pub fn new(capacity: usize) -> Self {
        let (sender, receiver) = mpsc::sync_channel::<Work>(capacity);
        std::thread::spawn(move || {
            while let Ok(work) = receiver.recv() {
                work();
            }
        });
        Self { sender }
    }

    pub fn shared() -> &'static Self {
        static QUEUE: LazyLock<PictureQueue> = LazyLock::new(|| PictureQueue::new(128));
        &QUEUE
    }

    pub fn submit<T: Send + 'static>(
        &self,
        cancellation: PictureCancellation,
        work: impl FnOnce() -> T + Send + 'static,
        deliver: impl FnOnce(T) + Send + 'static,
    ) -> bool {
        self.sender
            .try_send(Box::new(move || {
                if cancellation.is_cancelled() {
                    return;
                }
                let result = work();
                if !cancellation.is_cancelled() {
                    deliver(result);
                }
            }))
            .is_ok()
    }
}

#[derive(Debug)]
struct BudgetState {
    limit: usize,
    used: AtomicUsize,
}

#[derive(Clone)]
pub struct PictureBudget(Arc<BudgetState>);

#[derive(Debug)]
pub struct PictureReservation {
    state: Arc<BudgetState>,
    bytes: usize,
}

impl PictureBudget {
    pub fn new(limit: usize) -> Self {
        Self(Arc::new(BudgetState {
            limit,
            used: AtomicUsize::new(0),
        }))
    }

    pub fn shared() -> &'static Self {
        static BUDGET: LazyLock<PictureBudget> =
            LazyLock::new(|| PictureBudget::new(PREPARED_BYTES_LIMIT));
        &BUDGET
    }

    pub fn reserve(&self, bytes: usize) -> Option<PictureReservation> {
        self.0
            .used
            .try_update(Ordering::AcqRel, Ordering::Acquire, |used| {
                used.checked_add(bytes)
                    .filter(|total| *total <= self.0.limit)
            })
            .ok()?;
        Some(PictureReservation {
            state: Arc::clone(&self.0),
            bytes,
        })
    }

    pub fn reserve_raster(
        &self,
        width: u32,
        height: u32,
        copies: usize,
    ) -> Option<PictureReservation> {
        let bytes = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?
            .checked_mul(copies)?;
        self.reserve(bytes)
    }
}

impl Drop for PictureReservation {
    fn drop(&mut self) {
        self.state.used.fetch_sub(self.bytes, Ordering::AcqRel);
    }
}
