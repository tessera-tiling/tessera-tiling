// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt tests that need an X server: the HUD card as an X window of its own (size, position,
//! stacking), a chord another client holds on the root window, the real pointer on a control, the
//! keyboard in the folder dialog and a window of another application in front. They run on the xcb
//! platform inside the private server of the `x11` live session, never on a user's display, in one
//! binary because Qt runs once per process. A module whose prerequisite is missing prints
//! `UNRUN <prerequisite>`.
//!
//! # What this does not prove
//!
//! - The composition-root move, behavior on other compositors, or a layer-shell surface on KWin Wayland in a real session.

#[cfg(all(target_os = "linux", tessera_qt_available))]
mod accent_click;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod capped_window;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod folder_dialog;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod hud;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod hud_position;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod main_pane;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod notice_click;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod preferences_stacking;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod pro_background;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod shortcut;
#[cfg(all(target_os = "linux", tessera_qt_available))]
#[path = "../support/mod.rs"]
#[allow(dead_code, unused_imports, unused_macros)]
mod support;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod title_row_move;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod window;
#[cfg(all(target_os = "linux", tessera_qt_available))]
#[path = "../support/x11.rs"]
mod x11;

/// The QML modules the window needs: Kirigami and its FormCard addon.
#[cfg(all(target_os = "linux", tessera_qt_available))]
const KIRIGAMI: &[&str] = &["org/kde/kirigami", "org/kde/kirigamiaddons/formcard"];

/// The shortcut recorder needs the Quick Controls too.
#[cfg(all(target_os = "linux", tessera_qt_available))]
const KIRIGAMI_AND_QUICK: &[&str] = &[
    "org/kde/kirigami",
    "org/kde/kirigamiaddons/formcard",
    "org/kde/kquickcontrols",
];

/// The folder dialog comes from Qt's own module.
#[cfg(all(target_os = "linux", tessera_qt_available))]
const KIRIGAMI_AND_DIALOGS: &[&str] = &[
    "org/kde/kirigami",
    "org/kde/kirigamiaddons/formcard",
    "QtQuick/Dialogs",
];

#[cfg(all(target_os = "linux", tessera_qt_available))]
fn main() -> std::process::ExitCode {
    type Group = (
        &'static str,
        Option<support::unrun::Unrun>,
        &'static [(&'static str, fn())],
    );
    let groups: [Group; 11] = [
        (
            "accent_click",
            x11::unrun_reason(KIRIGAMI, &["xdotool"]),
            accent_click::TESTS,
        ),
        (
            "capped_window",
            x11::unrun_reason(KIRIGAMI, &[]),
            capped_window::TESTS,
        ),
        (
            "hud",
            x11::unrun_reason(KIRIGAMI, &["xprop", "xwininfo", "xdotool"]),
            hud::TESTS,
        ),
        (
            "hud_position",
            x11::unrun_reason(KIRIGAMI, &["xwininfo"]),
            hud_position::TESTS,
        ),
        (
            "main_pane",
            x11::unrun_reason(KIRIGAMI, &["xdotool"]),
            main_pane::TESTS,
        ),
        (
            "notice_click",
            x11::unrun_reason(KIRIGAMI, &["xwininfo", "xdotool"]),
            notice_click::TESTS,
        ),
        (
            "preferences_stacking",
            x11::unrun_reason(KIRIGAMI, &["xprop"]),
            preferences_stacking::TESTS,
        ),
        (
            "shortcut",
            x11::unrun_reason(KIRIGAMI_AND_QUICK, &["xdotool"]),
            shortcut::TESTS,
        ),
        (
            "title_row_move",
            x11::unrun_reason(KIRIGAMI, &["xdotool"]),
            title_row_move::TESTS,
        ),
        // These two register the same sections for the whole process.
        (
            "folder_dialog",
            x11::unrun_reason(KIRIGAMI_AND_DIALOGS, &["xdotool"]),
            folder_dialog::TESTS,
        ),
        (
            "pro_background",
            x11::unrun_reason(KIRIGAMI, &["xdotool", "xterm"]),
            pro_background::TESTS,
        ),
    ];
    let mut tests: Vec<(&str, fn())> = Vec::new();
    let mut skipped = Vec::new();
    for (name, reason, group) in groups {
        match reason {
            Some(reason) => {
                skipped.extend(
                    group
                        .iter()
                        .map(|(case, _)| (*case, reason.reason().to_owned())),
                );
                reason.skip(&format!("x11::{name}"));
            }
            None => tests.extend_from_slice(group),
        }
    }
    if tests.is_empty() {
        support::report_unrun_with_skips("x11", &[], &skipped, "no X11 test can run here");
        return support::unrun::unrun("x11", "no X11 test can run here (see the lines above)");
    }
    if skipped.is_empty() {
        support::run_binary("x11", &tests)
    } else {
        support::run_binary_with_skips("x11", &tests, &skipped)
    }
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
fn main() -> std::process::ExitCode {
    unrun::unrun_without_qt(
        "x11",
        "Qt is unavailable or the X11 tests are not supported on this platform",
    )
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
#[path = "../support/unrun_binary.rs"]
mod unrun;
