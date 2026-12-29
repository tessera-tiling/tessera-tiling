// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The window contract of the GTK window (the thin test of the kit): the scripted scenario of
//! the kit runs against the native window (sidebar, stack, toast, question, timers), and its
//! observations must equal the reference's. A window that restates a core value (the toast
//! lifetime, the section order) fails the step that sees it.

use tessera_ui_linux_test_support::gtk as support;

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::window_controller::{TimerId, WindowCommand, WindowHost};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui_gtk_toolkit::preferences::{NativeWindow, PlainLook, PreferencesServices};
use tessera_ui_test_support::conformance::{WindowHarness, assert_window_conforms};

/// The native window, with one core value restated when asked to, as a provider that kept its
/// own rule would.
struct Harness {
    inner: NativeWindow,
    toast_lifetime: bool,
    section_order: bool,
    section_order_after_toast: bool,
}

impl WindowHost for Harness {
    fn apply(&mut self, command: WindowCommand) {
        self.inner.apply(command);
    }
}

impl WindowHarness for Harness {
    fn visible(&self) -> bool {
        self.inner.visible()
    }
    fn section(&self) -> Option<SectionId> {
        self.inner.section()
    }
    fn toast_shown(&self) -> bool {
        self.inner.toast_shown()
    }
    fn question_open(&self) -> bool {
        self.inner.question_open()
    }
    fn focused(&self) -> Option<NodeId> {
        self.inner.focused()
    }
    fn armed(&self) -> Vec<TimerId> {
        self.inner.armed()
    }
    fn narrow(&self) -> bool {
        self.inner.narrow()
    }
    fn toast_lifetime(&self) -> Option<Duration> {
        self.inner
            .toast_lifetime()
            .map(|lifetime| lifetime + Duration::from_secs(u64::from(self.toast_lifetime)))
    }
    fn sidebar_order(&self) -> Vec<SectionId> {
        let mut order = self.inner.sidebar_order();
        if self.section_order || (self.section_order_after_toast && self.inner.toast_shown()) {
            order.reverse();
        }
        order
    }
}

fn harness(
    id: &str,
    toast_lifetime: bool,
    section_order: bool,
    section_order_after_toast: bool,
) -> Harness {
    let app = support::application(format!("app.tesseratiling.test.window_contract.{id}"));
    // The kit's scenario expects the sidebar of a session that offers every gated feature.
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.features = Default::default();
    let services = PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(())));
    Harness {
        inner: NativeWindow::new(&app, Rc::new(PlainLook), &services),
        toast_lifetime,
        section_order,
        section_order_after_toast,
    }
}

/// Runs `scenario` on the process main thread with a display, or says the test did not run.
fn live(test: &'static str, scenario: fn()) {
    gtk4::test_synced(move || {
        if gtk4::init().is_err() {
            tessera_ui_test_support::test_support::test_env::skip(
                test,
                "GTK display is unavailable",
            );
            return;
        }
        scenario();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_gtk_window_conforms_to_the_window_contract() {
    live("the_gtk_window_conforms_to_the_window_contract", || {
        let mut harness = harness("conforms", false, false, false);
        let mut controller = harness.inner.controller();
        assert_window_conforms(&mut controller, &mut harness);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_that_restates_a_core_value_fails_the_kit() {
    live("a_window_that_restates_a_core_value_fails_the_kit", || {
        for (id, lifetime, order, order_after_toast) in [
            ("lifetime", true, false, false),
            ("order", false, true, false),
            ("order-after-toast", false, false, true),
        ] {
            let expected = if order {
                "step `open` failed: sidebar order"
            } else if lifetime {
                "step `saved toast` failed: toast lifetime"
            } else {
                "step `saved toast` failed: sidebar order"
            };
            tessera_ui_test_support::expect_refusal(expected, || {
                let mut harness = harness(id, lifetime, order, order_after_toast);
                let mut controller = harness.inner.controller();
                assert_window_conforms(&mut controller, &mut harness);
            });
        }
    });
}
