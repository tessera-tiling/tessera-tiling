// SPDX-License-Identifier: GPL-3.0-or-later
//! What a binary that owns its Qt application adds to `base`: the windows it loaded, the private
//! X server check, skipping one test, and starting the application (`x11` and `qt_ui`; `runtime`
//! starts its own through `QtRuntime`).

use std::cell::RefCell;
use std::process::ExitCode;
use std::sync::atomic::Ordering;
use std::time::Duration;

use tessera_ui_qt::platform::shim::{self, Root};

#[path = "base.rs"]
mod base;

pub use base::*;

#[path = "card.rs"]
mod card;
#[path = "wait.rs"]
mod wait;

pub use card::assert_card_inside_panel;
pub use wait::wait_for;

use unrun::{SKIPPED, Unrun};

thread_local! {
    /// The windows the running test loaded: the shim never destroys one, so `destroy_loaded`
    /// does when the test ends.
    static LOADED: RefCell<Vec<Root>> = const { RefCell::new(Vec::new()) };
}

/// Keeps `root` (a window the test just loaded) to destroy when the test ends.
pub fn track(root: Option<Root>) -> Option<Root> {
    LOADED.with(|loaded| loaded.borrow_mut().extend(root));
    root
}

/// Destroys every window the test loaded. A window the shim keeps, hidden or not, still
/// re-evaluates its bindings on every `Refresh` the bus announces, so the later tests of a
/// binary that shares one process would pay for every earlier window.
fn destroy_loaded() {
    destroy_loaded_and_flush();
    shim::process_events(Duration::from_millis(10));
}

pub(crate) fn destroy_loaded_and_flush() {
    let loaded = LOADED.with(|loaded| std::mem::take(&mut *loaded.borrow_mut()));
    for root in loaded {
        // `QObject::deleteLater`: the window is deleted when the loop next turns.
        assert!(
            root.invoke("deleteLater"),
            "a loaded window refuses deleteLater"
        );
    }
    shim::flush_deferred_deletes();
}

fn set_reason(reason: &str) {
    unrun::REASON.with_borrow_mut(|value| *value = Some(reason.to_owned()));
}

impl Unrun {
    /// One test cannot run.
    pub fn skip(self, what: &str) {
        match self {
            Self::Tool(reason) => skip_test(what, &reason),
            Self::Profile(reason) => {
                set_reason(&reason);
                unrun::binary::report_reason(what, &reason);
                SKIPPED.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

/// Records a missing tool separately from an inapplicable profile.
pub fn skip_test(what: &str, reason: &str) {
    set_reason(reason);
    unrun::binary::report_reason(what, reason);
    SKIPPED.fetch_add(1, Ordering::Relaxed);
    unrun::TOOL_SKIPPED.fetch_add(1, Ordering::Relaxed);
}

/// Starts the one Qt application of the process `binary` and runs `tests` on its main thread.
/// A host that cannot start Qt prints `UNRUN`.
pub fn run_binary(binary: &str, tests: &[(&str, fn())]) -> ExitCode {
    run_binary_with_skips(binary, tests, &[])
}

pub fn run_binary_with_skips(
    binary: &str,
    tests: &[(&str, fn())],
    skips: &[(&str, String)],
) -> ExitCode {
    if let Some(reason) = unrun_reason() {
        report_unrun_with_skips(binary, tests, skips, reason.reason());
        return reason.report(binary);
    }
    // Qt of some systems writes to the journal when stderr is no terminal; `logged_on_stderr`
    // would then hear nothing and its test would pass.
    // SAFETY: Qt has not started and no other thread runs yet.
    unsafe { std::env::set_var("QT_FORCE_STDERR_LOGGING", "1") };
    tessera_ui_qt::init();
    let args = vec![format!("tessera-ui-qt-{binary}-test")];
    if !shim::app_new(&args, tessera_ui::APPLICATION_ID) {
        report_unrun_with_skips(
            binary,
            tests,
            skips,
            "Qt could not start on the offscreen platform",
        );
        return unrun::unrun(binary, "Qt could not start on the offscreen platform");
    }
    run_with_skips(binary, tests, skips, Some(destroy_loaded))
}
