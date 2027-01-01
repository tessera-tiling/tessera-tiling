// SPDX-License-Identifier: GPL-3.0-or-later
//! What a playback test fixes on the offer card: the picture width, the instant of the content
//! timeline, the motion setting and the colour under the pictures. Nothing sets it otherwise.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub struct ComparisonPin {
    /// Logical width of each picture.
    pub width: u32,
    pub elapsed: Duration,
    pub reduced: bool,
    /// The grey level of the card face: two captures over two faces give the pictures' alpha.
    pub ground: u8,
}

static PIN: Mutex<Option<ComparisonPin>> = Mutex::new(None);
static HELD: AtomicUsize = AtomicUsize::new(0);

pub fn pin_comparison(pin: Option<ComparisonPin>) {
    *PIN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = pin;
}

pub(super) fn pinned() -> Option<ComparisonPin> {
    *PIN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Prepared frame sets alive in this process.
pub fn retained_comparisons() -> usize {
    HELD.load(Ordering::SeqCst)
}

/// Counts one prepared frame set until its last owner lets it go.
#[derive(Debug)]
pub(super) struct Held;

impl Held {
    pub(super) fn new() -> Arc<Self> {
        HELD.fetch_add(1, Ordering::SeqCst);
        Arc::new(Self)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        HELD.fetch_sub(1, Ordering::SeqCst);
    }
}
