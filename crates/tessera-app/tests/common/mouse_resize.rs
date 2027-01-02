// SPDX-License-Identifier: GPL-3.0-or-later
//! The same gesture and frame checks in both compositor sessions.

use super::{Pointer, exercise};
use std::path::Path;
use std::time::Duration;
use tessera_backend_test_support::live_session::{
    exit_unrun, needs_disposable_desktop, tool_installed,
};
use tessera_core::geometry::Rect;
use tessera_ui_linux_test_support::gtk::wait_until_within;

const FRAME_DEADLINE: Duration = Duration::from_secs(5);
const HELD_WATCH: Duration = Duration::from_millis(500);

pub(super) const MIN_WIDTH: u32 = 400;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Case {
    LeftWindow,
    RightWindow,
    Disabled,
    OpenWindow,
    MinimumWidth,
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

#[test]
#[ignore = "disposable compositor session"]
fn border_stops_at_native_minimum() {
    exercise(Some(Case::MinimumWidth));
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
        config: &Path,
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
        let x = if from_right { split - 4 } else { split + 3 };
        let y = cells[held].y() + i32::try_from(cells[held].height() / 2).unwrap();
        let target = match self {
            Self::RightWindow => split + 200,
            Self::MinimumWidth => cells[left].x() + i32::try_from(MIN_WIDTH).unwrap() - 120,
            _ => split - 200,
        };
        let delta = target - split;
        // The resize border lies outside the frame, over the neighbour only while the window is on top.
        let middle = cells[held].x() + i32::try_from(cells[held].width() / 2).unwrap();
        pointer.press_at(middle, y);
        pointer.release_at(middle, y);
        pointer.move_to(x, y);
        pointer.press_at(x, y);
        for step in 1..=20 {
            pointer.move_to(x + step * delta / 20, y);
        }
        let pair_matches = |frames: &[Rect], l: i32, r: i32| {
            frames.len() == 2
                && [(left, cells[left].x(), l), (right, r, edge(cells[right]))]
                    .into_iter()
                    .all(|(i, start, end)| {
                        let f = frames[i];
                        f.x().abs_diff(start) <= 2
                            && edge(f).abs_diff(end) <= 2
                            && f.y().abs_diff(cells[i].y()) <= 2
                            && f.height().abs_diff(cells[i].height()) <= 2
                    })
        };
        let at_limit = |frames: &[Rect]| {
            frames.len() == 2
                && (MIN_WIDTH..=MIN_WIDTH + 48).contains(&frames[left].width())
                && pair_matches(frames, edge(frames[left]), edge(frames[left]))
        };
        let neighbour = if self == Self::Disabled {
            split
        } else {
            target
        };
        let mut during = Vec::new();
        let reached = wait_until_within(FRAME_DEADLINE, || {
            during = read(false);
            if self == Self::MinimumWidth {
                at_limit(&during)
            } else {
                pair_matches(&during, target, neighbour)
            }
        });
        let mut opened = Vec::new();
        let preserved = if reached && self == Self::OpenWindow {
            read(true);
            // The retile comes after the window appears, so watch the held one for the whole time.
            let displaced = wait_until_within(HELD_WATCH, || {
                opened = read(false);
                opened.get(held) != during.get(held)
            });
            !displaced && opened.len() == 3
        } else {
            true
        };
        // Release even when the held frames timed out, so the failure includes all phases.
        pointer.release_at(x + delta, y);
        let mut previous = Vec::new();
        // An early match can precede a late retile. Observe through the full second.
        wait_until_within(Duration::from_secs(1), || {
            previous = read(false);
            false
        });
        let after = read(false);
        let settled = match self {
            Self::MinimumWidth => previous == after && at_limit(&after),
            Self::Disabled => pair_matches(&after, split, split),
            Self::LeftWindow | Self::RightWindow => {
                previous == after && pair_matches(&after, target, target)
            }
            Self::OpenWindow => {
                let mut columns = after.clone();
                columns.sort_by_key(|r| r.x());
                previous == after
                    && columns.len() == 3
                    && columns
                        .windows(2)
                        .all(|pair| edge(pair[0]).abs_diff(pair[1].x()) <= 2)
            }
        };
        assert!(
            reached && preserved && settled,
            "expected held borders {target}, {neighbour}; before {cells:?}, during {during:?}, opened {opened:?}, after {after:?}"
        );
        if self == Self::LeftWindow {
            assert!(
                x + delta >= edge(during[held]),
                "release must be outside the held frame"
            );
            let width = edge(cells[right]).abs_diff(cells[left].x());
            let lands_on_divider = |ratio: f64| {
                (f64::from(width) * ratio - f64::from(after[left].width())).abs() <= 2.0
            };
            let saved_divider = |entry: &tessera_config::WorkspaceLayoutEntry| {
                entry.layout == tessera_core::layout::LayoutId::Column
                    && entry.main_pane_ratio.is_some_and(lands_on_divider)
            };
            let persisted = wait_until_within(FRAME_DEADLINE, || {
                let Ok((saved, _)) = tessera_config::load_config(config) else {
                    return false;
                };
                saved
                    .every_output_entry()
                    .as_ref()
                    .is_some_and(saved_divider)
                    || saved
                        .workspace_layout_entries()
                        .iter()
                        .any(|(&workspace, entry)| {
                            saved_divider(entry)
                                || saved
                                    .workspace_output_layout_entries(workspace)
                                    .values()
                                    .any(saved_divider)
                                || saved.bsp_splits(workspace).iter().any(|(key, weights)| {
                                    key.ends_with(":column")
                                        && weights.windows(2).any(|pair| {
                                            let left = f64::from(pair[0]);
                                            lands_on_divider(left / (left + f64::from(pair[1])))
                                        })
                                })
                        })
            });
            assert!(
                persisted,
                "the final column split was not saved to {config:?}: {after:?}\n{}",
                std::fs::read_to_string(config).unwrap_or_default()
            );
        }
    }
}
