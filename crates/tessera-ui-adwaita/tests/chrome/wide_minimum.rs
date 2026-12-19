// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window opens at its fixed width (`WindowSpec::PREFERENCES.width()`) in the side-by-side form,
//! and that form fits it in every shipped locale: the content never asks for more width than
//! the window has, so nothing widens the window or is cut off.

use crate::support;

use std::rc::Rc;
use std::sync::Mutex;

use gtk4::prelude::*;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

use crate::support::{OpenPreferences, each_look, settle_until, sidebar};

const WIDTH: i32 = WindowSpec::PREFERENCES.width() as i32;

/// What the scan found, kept here because the synced test body must be `'static`.
static FAILURES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// GTK measurement warnings ("Trying to measure ... for width of N, but it needs at least M")
/// logged since `mark`, while a locale's window was built and laid out.
fn measure_warnings(mark: usize) -> Vec<String> {
    support::warnings::since(mark)
        .into_iter()
        .map(|logged| logged.message)
        .filter(|message| message.contains("Trying to measure"))
        .collect()
}

fn minimum_width(look: Rc<dyn GtkLook>, locale: &'static str) -> i32 {
    // The window builds its text from the process language, not from the model: the builder
    // switches it, or every locale would be measured with the same negotiated catalog.
    let open = OpenPreferences::builder(look)
        .id("preferences_wide_minimum")
        .locale(locale)
        .open();
    let window = &open.window;
    settle_until("the side-by-side form at the fixed width", || {
        window.is_mapped() && window.width() == WIDTH && sidebar(window.upcast_ref()).is_mapped()
    });
    // The fixed width is lifted, so the minimum measured is what the form itself asks for.
    window.set_size_request(-1, -1);
    let (minimum, _, _, _) = window.measure(gtk4::Orientation::Horizontal, -1);
    minimum
}

/// Every locale is checked before the verdict, so one report lists them all.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_side_by_side_form_fits_the_fixed_width_in_every_locale() {
    if !crate::support::test_env::require_profile(
        "the_side_by_side_form_fits_the_fixed_width_in_every_locale",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    each_look(|style, look| {
        for locale in tessera_i18n::shipped_locales() {
            let mark = support::warnings::mark();
            let minimum = minimum_width(look.clone(), locale);
            if minimum > WIDTH {
                FAILURES.lock().expect("failures lock").push(format!(
                    "{style} look, locale '{locale}' needs {minimum} px, above {WIDTH} px"
                ));
            }
            for warning in measure_warnings(mark) {
                FAILURES
                    .lock()
                    .expect("failures lock")
                    .push(format!("{style} look, locale '{locale}': {warning}"));
            }
        }
    });
    let failures = std::mem::take(&mut *FAILURES.lock().expect("failures lock"));
    assert!(
        failures.is_empty(),
        "the side-by-side form is wider than the {WIDTH} px window:\n{}",
        failures.join("\n")
    );
}
