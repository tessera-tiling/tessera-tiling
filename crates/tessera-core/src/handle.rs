// SPDX-License-Identifier: GPL-3.0-or-later
//! Session epoch contract.

use std::fmt;
use std::num::NonZeroU64;

use serde::{Deserialize, Serialize};

/// Session epoch token representing one active backend or compositor session.
///
/// Reconnecting or restarting the WM/compositor initiates a new epoch.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct SessionEpoch(NonZeroU64);

impl SessionEpoch {
    /// Creates a new `SessionEpoch` from a non-zero integer.
    pub const fn new(raw: NonZeroU64) -> Self {
        Self(raw)
    }

    /// Attempts to construct a `SessionEpoch` from a raw u64.
    ///
    /// Returns `None` if `raw` is 0.
    pub const fn from_raw(raw: u64) -> Option<Self> {
        match NonZeroU64::new(raw) {
            Some(nz) => Some(Self(nz)),
            None => None,
        }
    }

    /// Returns the initial session epoch (epoch 1).
    pub const fn initial() -> Self {
        Self(NonZeroU64::MIN)
    }

    /// Chooses an epoch greater than `self` and no earlier than `clock_micros`.
    ///
    /// `None` means the monotonically increasing epoch space is exhausted.
    pub const fn next_after(self, clock_micros: u64) -> Option<Self> {
        let next = match self.get().checked_add(1) {
            Some(next) => next,
            None => return None,
        };
        let raw = if clock_micros > next {
            clock_micros
        } else {
            next
        };
        Self::from_raw(raw)
    }

    /// Returns the inner non-zero u64 representation.
    pub const fn raw(self) -> NonZeroU64 {
        self.0
    }

    /// Returns the underlying u64 value.
    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

impl fmt::Display for SessionEpoch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "epoch:{}", self.0)
    }
}
