// SPDX-License-Identifier: GPL-3.0-or-later
//! The frame around the picture of the spacing: its height and where the scene sits in it.

use crate::toolkit::drawn::DrawnValues;

/// Height of the frame of `width` px: the picture's, plus the panel strip when it shows.
pub fn screen_frame_height(width: i32, panel: bool, values: &DrawnValues) -> i32 {
    let screen = &values.screen;
    let strip = if panel {
        (screen.bar + screen.bar_gap) as i32
    } else {
        0
    };
    width * (screen.height + strip) / screen.width
}

/// Where the picture sits in a frame of `width` x `height` px: its left and top edge and the
/// scale of the scene. The panel strip adds its own room above the picture and never shrinks
/// it. `None` when the frame leaves no room.
pub fn screen_picture(
    width: f64,
    height: f64,
    panel: bool,
    values: &DrawnValues,
) -> Option<(f64, f64, f64)> {
    let screen = &values.screen;
    let area = values.preview.area;
    let (scene_width, scene_height) = (f64::from(area.width()), f64::from(area.height()));
    let inner_width = width - 2.0 * screen.padding;
    let mut top = screen.padding;
    if panel {
        top += screen.bar + screen.bar_gap;
    }
    let inner_height = height - top - screen.padding;
    if inner_width <= 0.0 || inner_height <= 0.0 {
        return None;
    }
    let scale = (inner_width / scene_width).min(inner_height / scene_height);
    Some((
        screen.padding + (inner_width - scene_width * scale) / 2.0,
        top + (inner_height - scene_height * scale) / 2.0,
        scale,
    ))
}
