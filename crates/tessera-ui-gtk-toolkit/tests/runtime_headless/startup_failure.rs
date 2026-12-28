// SPDX-License-Identifier: GPL-3.0-or-later
//! A provider whose toolkit fails to initialize in `startup` ends the run with
//! a failure code instead of exiting the process.
//!
//! the `x11-bare` live session runs `cargo test -p tessera-ui-gtk --test runtime_headless startup_failure::`.

use std::cell::Cell;
use std::rc::Rc;

use tessera_ui::AppLifecycle;
use tessera_ui_gtk_toolkit::GtkRuntimeAdapter;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_failed_startup_makes_run_return_failure_and_skips_activate() {
    tessera_ui_test_support::test_support::test_env::private_session_bus(
        "a_failed_startup_makes_run_return_failure_and_skips_activate",
    );
    gtk4::test_synced(|| {
        let runtime = GtkRuntimeAdapter::new(Rc::new(PlainLook));
        let activated = Rc::new(Cell::new(false));
        let seen = Rc::clone(&activated);
        runtime.connect_activate(Rc::new(move || seen.set(true)));
        runtime.connect_startup_fallible(|| Err(std::io::Error::other("toolkit failed")));

        assert_ne!(runtime.run(&["tessera"]), 0);
        assert!(!activated.get(), "no window is built on a failed toolkit");
    });
}
