// SPDX-License-Identifier: Elastic-2.0
use tessera_core::geometry::Rect;
use tessera_core::layout::{Placement, WindowId};
use tessera_worker::CustomLayoutService;

/// A service that starts the real `tessera-layout-worker` sidecar.
pub fn service() -> CustomLayoutService {
    CustomLayoutService::with_program(env!("CARGO_BIN_EXE_tessera-layout-worker"))
}

/// The placement `placements` is expected to return for a window.
pub fn placement(window: u64, x: i32, y: i32, width: u32, height: u32) -> Placement {
    Placement {
        window: WindowId::new(window),
        frame: Rect::new(x, y, width, height).expect("test frame is non-empty"),
    }
}
