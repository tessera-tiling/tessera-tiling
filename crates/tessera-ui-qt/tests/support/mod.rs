// SPDX-License-Identifier: GPL-3.0-or-later
//! What the `qt_ui` binary adds to `host` (see `base` for how the support is layered): the window
//! fixtures, the re-run under another environment, and the tests that need a QML module.

#[path = "host.rs"]
mod host;

pub use host::*;

pub mod badge;
pub mod colour;
pub mod diagram;
pub mod fixtures;
pub mod input;
pub mod picture;
#[path = "rerun.rs"]
pub mod rerun;

use tessera_ui_qt::platform::shim::Root;
thread_local! {
    static MISSING_CASES: std::cell::RefCell<Vec<(&'static str, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn take_missing_cases() -> Vec<(&'static str, String)> {
    MISSING_CASES.with_borrow_mut(std::mem::take)
}

pub fn show_card(
    root: Root,
    content: &tessera_ui_qt::hud::CardContent,
    drawn: &tessera_ui::toolkit::drawn::DrawnValues,
    direction: tessera_i18n::TextDirection,
    area: Option<tessera_core::geometry::Rect>,
    milliseconds: i32,
) {
    thread_local! {
        static WORKER: tessera_ui_qt::hud::ComparisonWorker = Default::default();
    }
    WORKER.with(|worker| {
        tessera_ui_qt::hud::show_card(worker, root, content, drawn, direction, area, milliseconds)
    });
}

/// Loads the QML file `url` as a window of the running test.
pub fn load(url: &str) -> Option<Root> {
    let root = track(tessera_ui_qt::platform::shim::load(url));
    root.into_iter().for_each(activated);
    root
}

/// Waits until the shown window `root` is active, on a Wayland compositor. KWin activates a new
/// window a moment after it maps, with a configure of the size the window first asked for, and
/// only the active window takes keys: a test that drives it sooner races the compositor.
pub fn activated(root: Root) {
    let wayland = std::env::var("QT_QPA_PLATFORM").is_ok_and(|platform| platform == "wayland");
    if wayland && root.is_active().is_some() {
        assert!(
            until(|| root.is_active() != Some(false)),
            "the compositor never activated the window"
        );
        // What the window does on activation runs on the next turns of the loop.
        settle();
    }
}

/// `tests` when the QML `module` is installed; else none, with an `UNRUN` line (a failure when
/// `TESSERA_REQUIRE_TOOLS` lists `qt`).
pub fn needing(module: &str, tests: &[(&'static str, fn())]) -> Vec<(&'static str, fn())> {
    if module_installed(module) {
        return tests.to_vec();
    }
    if std::env::var_os("TESSERA_TEST_REPORT").is_some() {
        MISSING_CASES.with_borrow_mut(|missing| {
            missing.extend(
                tests
                    .iter()
                    .map(|(name, _)| (*name, format!("the QML module {module} is not installed"))),
            );
        });
    }
    skip_test(module, &format!("the QML module {module} is not installed"));
    Vec::new()
}
