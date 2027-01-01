// SPDX-License-Identifier: GPL-3.0-or-later
//! The window contract (the thin test of the kit): the WinUI window host obeys the core
//! `WindowController` the way the reference host does, a window that restates a core value
//! fails the kit, the sidebar lists the sections the core's navigation names, the header's
//! Tiling switch is a search hit, and the cross-thread `ChangePort` is non-blocking with the
//! controller owning `ANSWER_TIMEOUT`.

use std::cell::RefCell;

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::change_port::ANSWER_TIMEOUT;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::window_controller::{
    TimerId, WindowCommand, WindowController, WindowHost, WindowInput,
};
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel, SessionTerms};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::conformance::{
    WindowHarness, assert_tiling_search_hits_header, assert_window_conforms,
};
use tessera_ui_windows::preferences::window::{
    DetachedOwner, OwnerChannel, WinUiApp, WinUiHost, WinUiPlatform,
};

struct WinUiHarness {
    host: WinUiHost,
    question: bool,
    order: Vec<SectionId>,
    mutate_toast_lifetime: bool,
    mutate_section_order: bool,
}

impl WindowHost for WinUiHarness {
    fn apply(&mut self, command: WindowCommand) {
        // The window asks its controller, and the one of the kit has no dialogs to show.
        match &command {
            WindowCommand::OpenQuestion(_) => self.question = true,
            WindowCommand::CloseQuestion | WindowCommand::Close => self.question = false,
            _ => {}
        }
        self.host.apply(command);
    }
}

impl WindowHarness for WinUiHarness {
    fn visible(&self) -> bool {
        self.host.visible()
    }

    fn section(&self) -> Option<SectionId> {
        self.host.section()
    }

    fn toast_shown(&self) -> bool {
        self.host.toast_shown()
    }

    fn question_open(&self) -> bool {
        self.question
    }

    fn focused(&self) -> Option<NodeId> {
        self.host.focused().cloned()
    }

    fn armed(&self) -> Vec<TimerId> {
        self.host.armed().to_vec()
    }

    fn narrow(&self) -> bool {
        self.host.narrow()
    }

    fn toast_lifetime(&self) -> Option<Duration> {
        self.host
            .toast_lifetime()
            .map(|lifetime| lifetime + Duration::from_secs(u64::from(self.mutate_toast_lifetime)))
    }

    fn sidebar_order(&self) -> Vec<SectionId> {
        let mut order = self.order.clone();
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
/// A model whose session offers every section, so the sidebar lists the whole table.
fn offering_every_section(localizer: &Localizer) -> PreferencesModel {
    let mut model = PreferencesModel::new(localizer);
    model.features = Default::default();
    model
}

fn app_for(localizer: &Localizer) -> (Rc<WinUiApp>, DetachedOwner) {
    let (channel, owner) = OwnerChannel::detached();
    let app = WinUiApp::new(
        offering_every_section(localizer),
        OpenWindows::Unsupported,
        channel,
        WinUiPlatform::headless(),
    );
    (app, owner)
}
#[test]
fn the_winui_window_conforms_to_the_window_contract() {
    let localizer = Localizer::with_locale("en");
    let (app, _wake) = app_for(&localizer);
    let mut harness = WinUiHarness {
        host: WinUiHost::default(),
        question: false,
        order: app.sections(),
        mutate_toast_lifetime: false,
        mutate_section_order: false,
    };
    assert_window_conforms(&mut controller(), &mut harness);
}

#[test]
fn a_window_that_restates_a_core_value_fails_the_kit() {
    let localizer = Localizer::with_locale("en");
    let (app, _wake) = app_for(&localizer);
    for (_name, mutate_toast_lifetime, mutate_section_order) in
        [("lifetime", true, false), ("order", false, true)]
    {
        let order = app.sections();
        let expected = if mutate_section_order {
            "step `open` failed: sidebar order"
        } else {
            "step `saved toast` failed: toast lifetime"
        };
        tessera_ui_test_support::expect_refusal(expected, move || {
            let mut harness = WinUiHarness {
                host: WinUiHost::default(),
                question: false,
                order,
                mutate_toast_lifetime,
                mutate_section_order,
            };
            assert_window_conforms(&mut controller(), &mut harness);
        });
    }
}

#[test]
fn the_header_tiling_switch_is_a_search_hit() {
    let localizer = Localizer::with_locale("en");
    let (app, _wake) = app_for(&localizer);
    assert_tiling_search_hits_header(
        |query| {
            app.search_hits(query)
                .into_iter()
                .map(|hit| hit.anchor)
                .collect()
        },
        &localizer,
    );
}

#[test]
fn the_winui_app_submits_non_blockingly_and_controller_owns_timeout() {
    let localizer = Localizer::with_locale("en");
    let (channel, _owner) = OwnerChannel::detached();
    let waiting = Rc::new(RefCell::new(0usize));
    let timers = Rc::new(RefCell::new(Vec::new()));
    let platform = WinUiPlatform {
        arm_timer: {
            let timers = Rc::clone(&timers);
            Rc::new(move |id, after| timers.borrow_mut().push((id, after)))
        },
        wait_change: {
            let waiting = Rc::clone(&waiting);
            Rc::new(move |_id, _rx| *waiting.borrow_mut() += 1)
        },
        ..WinUiPlatform::headless()
    };
    let app = WinUiApp::new(
        offering_every_section(&localizer),
        OpenWindows::Unsupported,
        channel,
        platform,
    );
    app.post(WindowInput::Open { page: None });
    assert!(app.host().visible());
    // Returns immediately even though nothing answers on the owner side.
    app.post(WindowInput::Submit(PreferencesChange::Relaunch));
    assert_eq!(*waiting.borrow(), 1);
    let &(timer, duration) = timers.borrow().last().expect("controller armed timeout");
    assert_eq!(duration, ANSWER_TIMEOUT);
    app.post(WindowInput::Timer(timer));
    assert!(
        app.notices().band().is_some(),
        "controller surfaces NoAnswer when its timer fires"
    );
}

#[test]
fn a_new_language_keeps_the_reading_direction_of_the_model() {
    use tessera_i18n::TextDirection::Rtl;
    let right_to_left = |locale| Localizer::with_locale(locale).with_text_direction(Rtl);
    let (app, _owner) = app_for(&right_to_left("en"));
    let (channel, _keep) = OwnerChannel::detached();
    app.reload(
        offering_every_section(&right_to_left("de")),
        OpenWindows::Unsupported,
        channel,
    );
    let shown = app.localizer();
    assert_eq!((shown.locale(), shown.text_direction()), ("de", Rtl));
}

#[test]
fn pro_pages_follow_the_license_in_an_open_window() {
    use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};
    let _pages = register();
    let words = tessera_i18n::Localizer::with_locale("en");
    let mut model = tessera_ui::PreferencesModel::new(&words);

    let (app, _owner) = app_for(&words);
    for active in [false, true, false, true] {
        let expected = update(&mut model, active);
        assert_eq!(
            expected.iter().filter(|(_, shown)| *shown).count(),
            if active { 5 } else { 1 }
        );
        let (channel, _keep) = OwnerChannel::detached();
        app.follow(model.clone(), OpenWindows::Unsupported, channel);
        for (section, visible) in expected {
            assert_eq!(app.sections().contains(&section), visible);
            assert_eq!(
                app.search_hits(&section.title(&words))
                    .iter()
                    .any(|hit| hit.section == section),
                visible
            );
        }
    }
}

#[test]
fn losing_sync_focuses_activate_without_presenting_the_window() {
    let mut host = WinUiHost::default();
    let row = tessera_ui_test_support::test_support::extension::navigation_fixture::background_loss(
        &mut host,
    );
    assert_eq!(host.focused(), Some(&row));
    assert!(!host.visible());
}
