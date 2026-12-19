// SPDX-License-Identifier: GPL-3.0-or-later
//! The libadwaita look the unit tests run with. The shared hooks live in
//! `tessera-ui-linux-test-support`; a unit test links this crate twice (itself and that
//! support crate), so the look is loaded here, with this copy of `look`.

use crate::provider::{AdwLook, look};

pub(crate) use tessera_ui_linux_test_support::adwaita::{
    PlainGtkStandIn, libadwaita_expected, resolve_look, suite_library, suite_trust,
};

/// The libadwaita look of this crate that the widget suites run with.
pub(crate) fn widget_suite_look() -> Option<AdwLook> {
    tessera_ui_linux_test_support::adwaita::suite_look_with(look)
}

/// `widget_suite_look` for a test that cannot run without it: when the look is left out the
/// test announces `UNRUN` and returns.
pub(crate) fn widget_suite_look_or_unrun(test: &str) -> Option<AdwLook> {
    let look = widget_suite_look();
    if look.is_none() {
        unrun_without_look(test);
    }
    look
}

/// The UNRUN of a test without the libadwaita look. A missing library fails under
/// `TESSERA_REQUIRE_TOOLS=libadwaita`; `TESSERA_UI=gtk` and an expected absence
/// ask for the absence, so they only print.
pub(crate) fn unrun_without_look(test: &str) {
    let asked = std::env::var(tessera_ui::UI_OVERRIDE_VARIABLE).is_ok_and(|v| v.trim() == "gtk")
        || libadwaita_expected() == Some(false);
    if asked {
        crate::test_env::skip(
            test,
            "libadwaita look is left out by TESSERA_UI or the expected absence",
        );
    } else {
        crate::test_env::unrun(test, "libadwaita", "libadwaita look is unavailable");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An expected absence on a host that loads the library is a failure, not a skip.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn widget_suite_look_panics_when_expectation_contradicts_the_host() {
        let test = "widget_suite_look_panics_when_expectation_contradicts_the_host";
        if !crate::test_env::require_profile(test, crate::DISPLAY_PROFILES) {
            return;
        }
        // `look()` registers GTK types, which only the thread `test_synced` keeps may do.
        gtk4::test_synced(move || {
            let loaded = look(
                tessera_i18n::FALLBACK_LOCALE,
                suite_library().as_deref(),
                &suite_trust(),
            );
            if loaded.is_err() {
                crate::test_env::skip(test, "the host does not load libadwaita");
                return;
            }
            let verdict = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                resolve_look(Some(false), loaded)
            }));
            assert!(
                verdict.is_err(),
                "an expected absence must panic when the library loads"
            );
        });
    }
}
