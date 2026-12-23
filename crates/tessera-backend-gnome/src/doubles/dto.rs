// SPDX-License-Identifier: GPL-3.0-or-later
//! Wire DTO factories shared by the GNOME tests. Callers vary a field with struct update:
//! `GnomeWindowDto { workspace: Some(1), ..window_dto(7) }`.

#![allow(dead_code, reason = "each test binary uses its own part")]

use crate::protocol::{GnomeOutputDto, GnomeWindowDto};
use tessera_backend_bridge::WindowStateDto;
use tessera_backend_bridge::{WireParent, WireRect, WireScale};
use tessera_core::geometry::Rect;

/// A 100x100 window at the origin on workspace 0, with no title, app id or output.
pub fn window_dto(id: u64) -> GnomeWindowDto {
    GnomeWindowDto {
        id,
        frame: WireRect::new(0, 0, 100, 100),
        client_rect: None,
        workspace: Some(0),
        state: WindowStateDto::default(),
        title: None,
        app_id: None,
        parent: WireParent::None,
        pid: None,
        min_size: None,
        max_size: None,
        output: None,
    }
}

/// A primary 1920x1080 output at the origin, scale 1.
pub fn output_dto(connector: &str) -> GnomeOutputDto {
    GnomeOutputDto {
        identity: None,
        connector: connector.to_owned(),
        geometry: WireRect::new(0, 0, 1920, 1080),
        work_area: WireRect::new(0, 0, 1920, 1080),
        scale: WireScale(1.0),
        primary: true,
        spans_workspaces: false,
        size_mm: None,
    }
}

pub fn rect(x: i32, y: i32, w: u32, h: u32) -> Rect {
    Rect::new(x, y, w, h).expect("valid rect")
}
