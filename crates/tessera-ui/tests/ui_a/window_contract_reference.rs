// SPDX-License-Identifier: GPL-3.0-or-later
//! The window contract against the reference host passes, and a host that drops one command
//! fails the step that sees it.

use tessera_ui::SectionId;
use tessera_ui::preferences::SessionTerms;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::window_controller::{
    TimerId, WindowCommand, WindowController, WindowHost,
};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::conformance::{ReferenceHost, WindowHarness, assert_window_conforms};

fn controller() -> WindowController {
    let window = NodeId::root(Surface::Preferences).child("window");
    WindowController::new(
        NoticesState::new(window.clone(), window.child("content"), true, false),
        SessionTerms::default(),
        std::rc::Rc::new(tessera_i18n::Localizer::with_locale("en")),
    )
}

#[test]
fn the_reference_host_conforms() {
    assert_window_conforms(&mut controller(), &mut ReferenceHost::default());
}

/// A reference host that ignores one kind of command, as a provider that kept its own rule would.
struct Dropping {
    inner: ReferenceHost,
    drop: Drop,
}

impl WindowHost for Dropping {
    fn apply(&mut self, command: WindowCommand) {
        if !(self.drop)(&command) {
            self.inner.apply(command);
        }
    }
}

impl WindowHarness for Dropping {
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
    fn toast_lifetime(&self) -> Option<std::time::Duration> {
        self.inner.toast_lifetime()
    }
    fn sidebar_order(&self) -> Vec<SectionId> {
        self.inner.sidebar_order()
    }
}

/// The reference host with one window-level core value restated by the provider.
#[derive(Clone, Copy, Debug)]
enum Mutation {
    ToastLifetime,
    SectionOrder,
    SectionOrderAfterToast,
    EscapePolicy,
}

struct Mutated {
    inner: ReferenceHost,
    mutation: Mutation,
}

impl WindowHost for Mutated {
    fn apply(&mut self, command: WindowCommand) {
        let command = match (self.mutation, command) {
            (Mutation::ToastLifetime, WindowCommand::ArmTimer(id, after)) => {
                WindowCommand::ArmTimer(id, after + std::time::Duration::from_secs(1))
            }
            // A provider whose Escape leaves the window open.
            (Mutation::EscapePolicy, WindowCommand::Close) => return,
            (_, command) => command,
        };
        self.inner.apply(command);
    }
}

impl WindowHarness for Mutated {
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
    fn toast_lifetime(&self) -> Option<std::time::Duration> {
        self.inner.toast_lifetime()
    }
    fn sidebar_order(&self) -> Vec<SectionId> {
        let mut order = self.inner.sidebar_order();
        let reversed = match self.mutation {
            Mutation::SectionOrder => true,
            // A provider that lists the sections in its own order once a toast floats.
            Mutation::SectionOrderAfterToast => self
                .inner
                .commands
                .iter()
                .any(|command| matches!(command, WindowCommand::ShowToast(_))),
            _ => false,
        };
        if reversed {
            order.reverse();
        }
        order
    }
}

#[test]
fn each_mutated_window_core_value_fails_the_contract_at_its_step() {
    let cases = [
        (Mutation::ToastLifetime, "saved toast"),
        (Mutation::SectionOrder, "open"),
        (Mutation::SectionOrderAfterToast, "saved toast"),
        (Mutation::EscapePolicy, "escape closes the window"),
    ];
    for (mutation, step) in cases {
        let result = std::panic::catch_unwind(|| {
            let mut host = Mutated {
                inner: ReferenceHost::default(),
                mutation,
            };
            assert_window_conforms(&mut controller(), &mut host);
        });
        let payload = result.expect_err("a mutated core value must fail the contract");
        let message = panic_message(payload.as_ref());
        assert!(
            message.contains(&format!("`{step}`")),
            "{mutation:?}: {message}"
        );
    }
}

#[test]
fn swapping_saved_toast_mutations_does_not_pass_the_controls() {
    for (mutation, expected, actual) in [
        (
            Mutation::ToastLifetime,
            "step `saved toast` failed: sidebar order",
            "step `saved toast` failed: toast lifetime",
        ),
        (
            Mutation::SectionOrderAfterToast,
            "step `saved toast` failed: toast lifetime",
            "step `saved toast` failed: sidebar order",
        ),
    ] {
        let failure = std::panic::catch_unwind(|| {
            tessera_ui_test_support::expect_refusal(expected, || {
                let mut host = Mutated {
                    inner: ReferenceHost::default(),
                    mutation,
                };
                assert_window_conforms(&mut controller(), &mut host);
            });
        })
        .expect_err("a different mutation must not satisfy the control");
        let message = panic_message(failure.as_ref());
        assert!(message.contains(actual), "{message}");
    }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .expect("window contract message")
}

type Drop = fn(&WindowCommand) -> bool;

fn fails_when_dropping(drop: Drop) -> String {
    let result = std::panic::catch_unwind(|| {
        let mut host = Dropping {
            inner: ReferenceHost::default(),
            drop,
        };
        assert_window_conforms(&mut controller(), &mut host);
    });
    let payload = result.expect_err("a host that drops a command must fail the contract");
    panic_message(payload.as_ref()).to_owned()
}

#[test]
fn each_dropped_command_fails_its_step() {
    let cases: [(Drop, &str); 6] = [
        (|c| matches!(c, WindowCommand::Focus(_)), "open"),
        (|c| matches!(c, WindowCommand::Show(_)), "open"),
        (|c| matches!(c, WindowCommand::Form { .. }), "narrow form"),
        (|c| matches!(c, WindowCommand::ShowToast(_)), "saved toast"),
        (|c| matches!(c, WindowCommand::HideToast), "toast expiry"),
        (
            |c| matches!(c, WindowCommand::Close),
            "escape closes the window",
        ),
    ];
    for (drop, step) in cases {
        let message = fails_when_dropping(drop);
        assert!(message.contains(&format!("`{step}`")), "{step}: {message}");
    }
}

#[test]
fn the_core_search_offers_the_header_tiling_switch_in_every_locale() {
    use tessera_ui_test_support::conformance::assert_tiling_search_hits_header;
    for locale in tessera_i18n::shipped_locales() {
        let localizer = tessera_i18n::Localizer::with_locale(locale);
        let model = tessera_ui::view_model::UiModel::for_locale(locale).preferences;
        let index = tessera_ui::build_search_index(&localizer).offered(&model);
        assert_tiling_search_hits_header(
            |query| {
                index
                    .search(query)
                    .into_iter()
                    .map(|hit| hit.entry.anchor.clone())
                    .collect()
            },
            &localizer,
        );
    }
}

#[test]
fn a_search_that_drops_the_tiling_row_fails_the_contract() {
    use tessera_ui_test_support::conformance::assert_tiling_search_hits_header;
    let dropped = std::panic::catch_unwind(|| {
        let localizer = tessera_i18n::Localizer::with_locale("en");
        assert_tiling_search_hits_header(|_| Vec::new(), &localizer);
    });
    assert!(dropped.is_err());
}
