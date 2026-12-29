// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared resource limits and background work for artwork pictures.

use std::sync::{
    Arc, LazyLock, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc::{self, SyncSender},
};

use super::PREPARED_BYTES_LIMIT;

/// Upper bound for an RGBA PNG using `png::Compression::Fastest` without metadata.
pub fn png_rgba_bound(width: u32, height: u32) -> Option<usize> {
    if width == 0 || height == 0 {
        return None;
    }
    let rows = (width as usize)
        .checked_mul(4)?
        .checked_add(1)?
        .checked_mul(height as usize)?;
    let deflate = rows
        .checked_add(rows.div_ceil(u16::MAX as usize).checked_mul(5)?)?
        .checked_add(6)?;
    let chunks = deflate.div_ceil(i32::MAX as usize).checked_mul(12)?;
    45usize.checked_add(deflate)?.checked_add(chunks)
}

/// Preparation bytes for two RGBA copies and, when encoded, a bounded PNG.
pub fn picture_preparation_bytes(width: u32, height: u32, encoded: bool) -> Option<usize> {
    let raster = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(8)?;
    if encoded {
        raster.checked_add(png_rgba_bound(width, height)?)
    } else {
        Some(raster)
    }
}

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

struct Delivery<T, F: FnOnce(Option<T>)>(Arc<Mutex<Option<F>>>, std::marker::PhantomData<T>);

impl<T, F: FnOnce(Option<T>)> Delivery<T, F> {
    fn take(&self) -> Option<F> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }
    fn complete(self, value: T) {
        if let Some(deliver) = self.take() {
            deliver(Some(value));
        }
    }
}

impl<T, F: FnOnce(Option<T>)> Drop for Delivery<T, F> {
    fn drop(&mut self) {
        if let Some(deliver) = self.take() {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| deliver(None)));
        }
    }
}

pub struct PictureQueue {
    sender: SyncSender<Work>,
}

impl PictureQueue {
    pub fn new(capacity: usize) -> Self {
        let (sender, receiver) = mpsc::sync_channel::<Work>(capacity);
        std::thread::spawn(move || {
            while let Ok(work) = receiver.recv() {
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).is_err() {
                    tracing::error!("artwork picture worker panicked");
                }
            }
        });
        Self { sender }
    }

    pub fn shared() -> &'static Self {
        static QUEUE: LazyLock<PictureQueue> = LazyLock::new(|| PictureQueue::new(128));
        &QUEUE
    }

    /// Returns the untouched delivery callback when the job was not accepted.
    #[must_use = "a refused job must be retried or otherwise handled"]
    pub fn submit<T: Send + 'static, F: FnOnce(Option<T>) + Send + 'static>(
        &self,
        cancellation: PictureCancellation,
        work: impl FnOnce() -> T + Send + 'static,
        deliver: F,
    ) -> Result<(), F> {
        let callback = Arc::new(Mutex::new(Some(deliver)));
        let delivery = Delivery(Arc::clone(&callback), std::marker::PhantomData);
        let job = Box::new(move || {
            if cancellation.is_cancelled() {
                return;
            }
            let result = work();
            if !cancellation.is_cancelled() {
                delivery.complete(result);
            }
        });
        match self.sender.try_send(job) {
            Ok(()) => Ok(()),
            Err(error) => {
                let deliver = callback
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take()
                    .expect("refused job retains callback");
                drop(error);
                Err(deliver)
            }
        }
    }
}

#[derive(Default)]
struct BudgetWaiters {
    next: u64,
    callbacks: Vec<(u64, Box<dyn FnOnce() + Send>)>,
}

struct BudgetState {
    limit: usize,
    used: AtomicUsize,
    waiters: Mutex<BudgetWaiters>,
}

impl std::fmt::Debug for BudgetState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BudgetState")
            .field("limit", &self.limit)
            .field("used", &self.used)
            .finish_non_exhaustive()
    }
}

pub enum PictureBudgetRequest {
    Reserved(PictureReservation),
    Waiting(PictureBudgetWait),
}

pub struct PictureBudgetWait {
    state: Arc<BudgetState>,
    id: u64,
}

impl Drop for PictureBudgetWait {
    fn drop(&mut self) {
        let callback = {
            let mut waiters = self
                .state
                .waiters
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            waiters
                .callbacks
                .iter()
                .position(|(id, _)| *id == self.id)
                .map(|index| waiters.callbacks.remove(index))
        };
        drop(callback);
    }
}

#[derive(Clone)]
pub struct PictureBudget(Arc<BudgetState>);

/// Counts a preparation or retained future frames until they are shown or discarded.
/// The visible frame is not counted.
/// The visible frame includes the native image and everything the toolkit must retain to show it, including an encoded source.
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
            waiters: Mutex::new(BudgetWaiters::default()),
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

    /// Returns `None` and logs an adapter fault when bytes exceed the total limit.
    /// The adapter must report `Failed` for its ticket instead of waiting.
    #[must_use]
    pub fn reserve_or_wait(
        &self,
        bytes: usize,
        notify: impl FnOnce() + Send + 'static,
    ) -> Option<PictureBudgetRequest> {
        if bytes > self.0.limit {
            tracing::warn!(target: "tessera_ui::artwork_playback", bytes, limit = self.0.limit, "artwork adapter requested an oversized reservation");
            return None;
        }
        let mut waiters = self
            .0
            .waiters
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(reservation) = self.reserve(bytes) {
            return Some(PictureBudgetRequest::Reserved(reservation));
        }
        let id = waiters.next;
        waiters.next = waiters
            .next
            .checked_add(1)
            .expect("budget waiter identifiers exhausted");
        waiters.callbacks.push((id, Box::new(notify)));
        Some(PictureBudgetRequest::Waiting(PictureBudgetWait {
            state: Arc::clone(&self.0),
            id,
        }))
    }

    pub fn reserve_raster(
        &self,
        width: u32,
        height: u32,
        copies: usize,
    ) -> Option<PictureReservation> {
        self.reserve_picture(width, height, copies, 0)
    }

    pub fn reserve_picture(
        &self,
        width: u32,
        height: u32,
        raster_copies: usize,
        encoded_bytes: usize,
    ) -> Option<PictureReservation> {
        let bytes = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?
            .checked_mul(raster_copies)?
            .checked_add(encoded_bytes)?;
        self.reserve(bytes)
    }
}

impl PictureReservation {
    /// Releases surplus bytes; returns false without changing the reservation if it would grow.
    pub fn shrink_to(&mut self, bytes: usize) -> bool {
        let Some(released) = self.bytes.checked_sub(bytes) else {
            return false;
        };
        self.bytes = bytes;
        self.state.release(released);
        true
    }
}

impl BudgetState {
    fn release(&self, bytes: usize) {
        if bytes == 0 {
            return;
        }
        let callbacks = {
            let mut waiters = self
                .waiters
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            self.used.fetch_sub(bytes, Ordering::AcqRel);
            std::mem::take(&mut waiters.callbacks)
        };
        for (_, notify) in callbacks {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(notify)).is_err() {
                tracing::error!("artwork budget notification panicked");
            }
        }
    }
}

impl Drop for PictureReservation {
    fn drop(&mut self) {
        self.state.release(self.bytes);
    }
}
