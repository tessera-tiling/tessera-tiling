// SPDX-License-Identifier: GPL-3.0-or-later
//! Rectangle helpers shared with `#[path]` by the test binaries that need a literal `Rect`.
#![allow(dead_code)]

use tessera_core::geometry::Rect;

pub fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("test rectangle must be non-empty")
}

/// Exclusive right and bottom edges, for tests that compare distances to a screen edge.
pub trait RectEdges {
    fn right(&self) -> i32;
    fn bottom(&self) -> i32;
}

impl RectEdges for Rect {
    fn right(&self) -> i32 {
        self.x() + self.width() as i32
    }

    fn bottom(&self) -> i32 {
        self.y() + self.height() as i32
    }
}
