// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! A vertical column of views for the custom page bodies: each item goes below the
//! previous one, across the whole width, and the column is as tall as its items.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::NSView;

use crate::preferences::widgets::{self, Anchor, close_column, place_inset};

pub struct Column {
    view: Retained<NSView>,
    bottom: Anchor,
}

impl Column {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let view = widgets::view(mtm);
        let bottom = view.topAnchor();
        Self { view, bottom }
    }

    /// `item` across the width of the column, `gap` below the previous one.
    pub fn fill(&mut self, item: &NSView, gap: f64) {
        place_inset(&self.view, item, &mut self.bottom, gap, (0.0, 0.0));
    }

    /// The column, as tall as its items.
    pub fn finish(self) -> Retained<NSView> {
        close_column(&self.view, &self.bottom, 0.0);
        self.view
    }
}
