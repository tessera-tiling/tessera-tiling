// SPDX-License-Identifier: GPL-3.0-or-later
//! The same gesture and frame checks in both compositor sessions.

use super::{Pointer, exercise};
use std::thread::sleep;
use std::time::Duration;
use tessera_backend_test_support::live_session::{
    exit_unrun, needs_disposable_desktop, tool_installed,
};
use tessera_core::geometry::Rect;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Case {
    LeftWindow,
    RightWindow,
    Disabled,
    OpenWindow,
}

#[test]
#[ignore = "disposable compositor session"]
fn pull_right_edge() {
    exercise(Some(Case::LeftWindow));
}

#[test]
#[ignore = "disposable compositor session"]
fn pull_left_edge() {
    exercise(Some(Case::RightWindow));
}

#[test]
#[ignore = "disposable compositor session"]
fn disabled_restores_split() {
    exercise(Some(Case::Disabled));
}

#[test]
#[ignore = "disposable compositor session"]
fn open_during_resize() {
    exercise(Some(Case::OpenWindow));
}

impl Case {
    pub(super) fn prepare(tools: &[&str], probe: &str) {
        needs_disposable_desktop("mouse_resize");
        for key in [
            "XDG_RUNTIME_DIR",
            "WAYLAND_DISPLAY",
            "DBUS_SESSION_BUS_ADDRESS",
        ] {
            if std::env::var_os(key).is_none() {
                exit_unrun("mouse_resize", key, "missing desktop session variable");
            }
        }
        for tool in tools {
            if !tool_installed(tool) {
                exit_unrun("mouse_resize", tool, "missing live fixture dependency");
            }
        }
        if !std::process::Command::new("python3")
            .args(["-c", probe])
            .status()
            .is_ok_and(|status| status.success())
        {
            exit_unrun(
                "mouse_resize",
                "python3",
                "missing pointer or window fixture libraries",
            );
        }
    }

    pub(super) fn config(self) -> String {
        format!(
            "tiling-enabled: true\nlayouts:\n  - column\nwindow-margins: false\nfloat-small-windows: false\nmouse-resizes-windows: {}\n",
            self != Self::Disabled
        )
    }

    pub(super) fn check(
        self,
        pointer: &mut Pointer,
        cells: &[Rect],
        mut read: impl FnMut(bool) -> Vec<Rect>,
    ) {
        let left = usize::from(cells[0].x() > cells[1].x());
        let right = 1 - left;
        let edge = |r: Rect| r.x() + i32::try_from(r.width()).unwrap();
        let split = cells[right].x();
        assert!(
            edge(cells[left]).abs_diff(split) <= 2,
            "expected two columns: {cells:?}"
        );
        let from_right = self == Self::RightWindow;
        let held = if from_right { right } else { left };
        let x = if from_right { split + 1 } else { split - 2 };
        let y = cells[held].y() + i32::try_from(cells[held].height() / 2).unwrap();
        let delta = if from_right { 200 } else { -200 };
        pointer.move_to(x, y);
        pointer.press_at(x, y);
        for step in 1..=20 {
            pointer.move_to(x + step * delta / 20, y);
            sleep(Duration::from_millis(30));
        }
        sleep(Duration::from_millis(300));
        let during = read(false);
        let opened = if self == Self::OpenWindow {
            read(true);
            sleep(Duration::from_millis(500));
            Some(read(false))
        } else {
            None
        };
        pointer.release_at(x + delta, y);
        sleep(Duration::from_secs(1));
        let after = read(false);
        let check_pair = |frames: &[Rect], l: i32, r: i32| {
            for (i, start, end) in [(left, cells[left].x(), l), (right, r, edge(cells[right]))] {
                let f = frames[i];
                assert!(
                    f.x().abs_diff(start) <= 2
                        && edge(f).abs_diff(end) <= 2
                        && f.y().abs_diff(cells[i].y()) <= 2
                        && f.height().abs_diff(cells[i].height()) <= 2,
                    "expected borders {l}, {r}; before {cells:?}, held {during:?}, released {after:?}"
                );
            }
        };
        let target = split + delta;
        if self == Self::Disabled {
            check_pair(&during, target, split);
            check_pair(&after, split, split);
        } else {
            check_pair(&during, target, target);
            if let Some(opened) = opened {
                assert_eq!(opened.len(), 3);
                assert_eq!(
                    opened[held], during[held],
                    "the new window displaced the held one"
                );
                let mut columns = after.clone();
                columns.sort_by_key(|r| r.x());
                assert_eq!(columns.len(), 3);
                assert!(
                    columns
                        .windows(2)
                        .all(|pair| edge(pair[0]).abs_diff(pair[1].x()) <= 2),
                    "not three adjacent columns: {after:?}"
                );
            } else {
                check_pair(&after, target, target);
            }
        }
    }
}
