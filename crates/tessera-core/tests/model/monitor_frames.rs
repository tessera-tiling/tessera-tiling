// SPDX-License-Identifier: GPL-3.0-or-later
//! The size a monitor is shown at is its whole frame, not the work area its panels leave.
use tessera_core::geometry::Rect;
use tessera_core::model::{OutputId, Session};

#[test]
fn a_monitor_with_a_panel_is_shown_at_its_frame_not_its_work_area() {
    let mut state = Session::default();
    let portrait = OutputId::new(0);
    state.set_work_area(portrait, Rect::new(0, 0, 1080, 1890).unwrap());
    state.outputs[0].frame = Some(Rect::new(0, 0, 1080, 1920).unwrap());
    // No frame observed: the work area is all there is to show.
    let bare = OutputId::new(1);
    state.set_work_area(bare, Rect::new(1080, 0, 2560, 1440).unwrap());
    state.outputs[1].frame = None;

    let frames = state.monitor_frames();

    assert_eq!(frames[&portrait], Rect::new(0, 0, 1080, 1920).unwrap());
    assert_eq!(frames[&bare], Rect::new(1080, 0, 2560, 1440).unwrap());
}
