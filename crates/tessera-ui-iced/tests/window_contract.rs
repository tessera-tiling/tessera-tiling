// SPDX-License-Identifier: GPL-3.0-or-later
//! The window contract (the thin test of the kit): the iced window state obeys the core
//! `WindowController` the way the reference host does, and a window that restates a core value
//! fails the kit.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::window_controller::{
    TimerId, WindowCommand, WindowController, WindowHost,
};
use tessera_ui::preferences::{PreferencesModel, SessionTerms};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_iced::WindowState;
use tessera_ui_test_support::conformance::{WindowHarness, assert_window_conforms};

#[derive(Default)]
struct IcedHarness {
    state: WindowState,
    mutate_toast_lifetime: bool,
    mutate_section_order: bool,
}

impl WindowHost for IcedHarness {
    fn apply(&mut self, command: WindowCommand) {
        self.state.apply(command);
    }
}

impl WindowHarness for IcedHarness {
    fn visible(&self) -> bool {
        self.state.visible()
    }

    fn section(&self) -> Option<SectionId> {
        self.state.section()
    }

    fn toast_shown(&self) -> bool {
        self.state.toast_shown()
    }

    fn question_open(&self) -> bool {
        self.state.question_open()
    }

    fn focused(&self) -> Option<NodeId> {
        self.state.focused().cloned()
    }

    fn armed(&self) -> Vec<TimerId> {
        self.state.armed().to_vec()
    }

    fn narrow(&self) -> bool {
        self.state.narrow()
    }

    fn toast_lifetime(&self) -> Option<Duration> {
        self.state
            .toast_lifetime()
            .map(|lifetime| lifetime + Duration::from_secs(u64::from(self.mutate_toast_lifetime)))
    }

    fn sidebar_order(&self) -> Vec<SectionId> {
        // The window lists the sections its model offers, as `sections` does in the window; the
        // session offers every gated feature.
        let mut preferences = PreferencesModel::new(&Localizer::with_locale("en"));
        preferences.custom_layouts = tessera_ui::extension::FeatureGate::Locked;
        let mut order: Vec<SectionId> = WindowState::sidebar_order()
            .iter()
            .copied()
            .filter(|section| section.offered(&preferences))
            .collect();
        if self.mutate_section_order {
            order.reverse();
        }
        order
    }
}

fn controller() -> WindowController {
    let window = NodeId::root(Surface::Preferences).child("window");
    WindowController::new(
        NoticesState::new(window.clone(), window.child("content"), true, false),
        SessionTerms::default(),
        Rc::new(Localizer::with_locale("en")),
    )
}

#[test]
fn the_iced_window_conforms_to_the_window_contract() {
    assert_window_conforms(&mut controller(), &mut IcedHarness::default());
}

#[test]
fn a_window_that_restates_a_core_value_fails_the_kit() {
    for (name, mutate_toast_lifetime, mutate_section_order) in
        [("lifetime", true, false), ("order", false, true)]
    {
        let outcome = catch_unwind(AssertUnwindSafe(move || {
            let mut harness = IcedHarness {
                mutate_toast_lifetime,
                mutate_section_order,
                ..IcedHarness::default()
            };
            assert_window_conforms(&mut controller(), &mut harness);
        }));
        assert!(
            outcome.is_err(),
            "the kit must fail a window that restates the {name}"
        );
    }
}
