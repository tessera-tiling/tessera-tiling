// SPDX-License-Identifier: GPL-3.0-or-later
//! Window fixtures shared with `#[path]` by the test binaries that need a plain window.
#![allow(dead_code)]

use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, WorkspaceId};
use tessera_core::observed::Window;

/// A neutral 800x600 window on `output`, `workspace`.
pub fn window_on(id: u64, output: OutputId, workspace: WorkspaceId) -> Window {
    let mut w = Window::new(WindowId::new(id), output, workspace);
    w.observed.client = Rect::new(0, 0, 800, 600);
    w
}

/// A neutral 800x600 window on output 0, workspace 0.
pub fn window(id: u64) -> Window {
    window_on(id, OutputId::new(0), WorkspaceId::new(0))
}
