// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::WindowIdentity;
use tessera_core::geometry::Rect;
use tessera_core::layout::{WindowId, layout_windows};
use tessera_core::model::{OutputId, WorkspaceId};
use tessera_core::observed::Window;

fn win(id: u64, class: &str) -> Window {
    let mut w = Window::new(WindowId::new(id), OutputId::new(0), WorkspaceId::new(0));
    w.observed.identity = WindowIdentity {
        class: class.into(),
        ..WindowIdentity::default()
    };
    w
}

fn order(windows: &[Window], focused: Option<WindowId>) -> Vec<WindowId> {
    let area = Rect::new(0, 0, 10, 10).unwrap();
    layout_windows(windows, &[], focused, area)
        .iter()
        .map(|placed| placed.window.id())
        .collect()
}

#[test]
fn focused_applications_windows_come_first_keeping_relative_order() {
    let windows = [win(1, "a"), win(2, "b"), win(3, "a"), win(4, "b")];

    assert_eq!(
        order(&windows, Some(WindowId::new(3))),
        [
            WindowId::new(1),
            WindowId::new(3),
            WindowId::new(2),
            WindowId::new(4)
        ]
    );
}

#[test]
fn the_other_application_moves_first_when_its_window_is_focused() {
    let windows = [win(1, "a"), win(2, "b"), win(3, "a"), win(4, "b")];

    assert_eq!(
        order(&windows, Some(WindowId::new(2))),
        [
            WindowId::new(2),
            WindowId::new(4),
            WindowId::new(1),
            WindowId::new(3)
        ]
    );
}

#[test]
fn no_focused_window_keeps_input_order() {
    let windows = [win(1, "a"), win(2, "b")];

    assert_eq!(order(&windows, None), [WindowId::new(1), WindowId::new(2)]);
}

#[test]
fn focused_window_without_identity_keeps_input_order() {
    let windows = [win(1, "a"), win(2, ""), win(3, "")];

    assert_eq!(
        order(&windows, Some(WindowId::new(2))),
        [WindowId::new(1), WindowId::new(2), WindowId::new(3)]
    );
}

#[test]
fn focused_window_absent_from_input_keeps_input_order() {
    let windows = [win(1, "a"), win(2, "b")];

    assert_eq!(
        order(&windows, Some(WindowId::new(9))),
        [WindowId::new(1), WindowId::new(2)]
    );
}
