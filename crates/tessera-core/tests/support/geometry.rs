// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout input fixtures shared with `#[path]` by the test binaries that feed `compute_layout`.
#![allow(dead_code)]

use tessera_core::layout::{WindowId, WindowTile};

/// The tile of window `id`.
pub fn tile(id: u64) -> WindowTile {
    WindowTile {
        window: WindowId::new(id),
    }
}

/// Tiles for windows `1..=count`, in order.
pub fn tiles(count: u64) -> Vec<WindowTile> {
    (1..=count).map(tile).collect()
}

/// Tiles for exactly the windows in `ids`, in the given order.
pub fn tiles_of(ids: &[u64]) -> Vec<WindowTile> {
    ids.iter().copied().map(tile).collect()
}
