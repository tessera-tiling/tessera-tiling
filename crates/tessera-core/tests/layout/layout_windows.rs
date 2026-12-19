// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Rect;
use tessera_core::layout::{WindowId, layout_windows};
use tessera_core::model::{OutputId, WorkspaceId};
use tessera_core::observed::Window;

fn win(id: u64, frame: Option<Rect>) -> Window {
    let mut w = Window::new(WindowId::new(id), OutputId::new(0), WorkspaceId::new(0));
    w.observed.frame = frame;
    w
}

#[test]
fn drops_minimized_keeps_order_defaults_frame_and_flags_focus() {
    let area = Rect::new(0, 0, 800, 600).unwrap();
    let own = Rect::new(10, 20, 300, 200).unwrap();
    let windows = [win(1, None), win(2, Some(own)), win(3, None)];

    let out = layout_windows(&windows, &[WindowId::new(1)], Some(WindowId::new(2)), area);

    let ids: Vec<_> = out.iter().map(|w| w.window.id()).collect();
    assert_eq!(ids, [WindowId::new(2), WindowId::new(3)]);
    assert_eq!(out[0].frame, own);
    assert!(out[0].is_focused);
    assert_eq!(out[1].frame, area);
    assert!(!out[1].is_focused);
}

#[test]
fn no_focus_flags_nothing() {
    let area = Rect::new(0, 0, 10, 10).unwrap();
    let windows = [win(1, None)];
    let out = layout_windows(&windows, &[], None, area);
    assert!(!out[0].is_focused);
}
