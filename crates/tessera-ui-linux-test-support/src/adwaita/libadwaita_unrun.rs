// SPDX-License-Identifier: GPL-3.0-or-later
//! The guard of a test that needs the libadwaita library.

use tessera_ui_test_support::test_support::test_env;

/// Whether the libadwaita look loads. Without it the test announces `UNRUN` (a
/// failure under `TESSERA_REQUIRE_TOOLS=libadwaita`) and the caller returns, before any
/// `adwaita_look`. `TESSERA_EXPECT_LIBADWAITA=present` still panics inside `widget_suite_look`.
///
/// The probe calls the `adw_*_get_type` functions, and GTK registers its types without a
/// lock: two threads probing at once register `GtkWidget` twice and crash the process. So
/// the probe runs on the one thread `test_synced` keeps, as every other GTK call of a test.
pub fn libadwaita_or_unrun(test: &str) -> bool {
    let probe = || super::widget_suite_look().is_some();
    // A test already on that thread cannot queue behind itself.
    let present = if gtk4::is_initialized_main_thread() {
        probe()
    } else {
        gtk4::test_synced(probe)
    };
    if !present {
        test_env::unrun(test, "libadwaita", "libadwaita look is unavailable");
    }
    present
}
