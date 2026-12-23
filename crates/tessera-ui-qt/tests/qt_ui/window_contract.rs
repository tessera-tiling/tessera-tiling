// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt window host obeys the core `WindowController` contract in the offscreen runner.

mod contract {
    use crate::support;
    use std::cell::RefCell;
    use std::rc::Rc;
    use tessera_i18n::Localizer;
    use tessera_ui::SectionId;
    use tessera_ui::UnsupportedOpener;
    use tessera_ui::preferences::PreferencesChange;
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::preferences::SessionTerms;
    use tessera_ui::preferences::pages::notices::state::NoticesState;
    use tessera_ui::preferences::window_controller::WindowInput;
    use tessera_ui::preferences::window_controller::{
        TimerId, WindowCommand, WindowController, WindowHost,
    };
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui_qt::preferences::QtHost;
    use tessera_ui_qt::preferences::app::{AppParts, Platform, QtApp};
    use tessera_ui_qt::preferences::window::Services;
    use tessera_ui_test_support::conformance::{
        WindowHarness, assert_tiling_search_hits_header, assert_window_conforms,
    };

    struct QtHarness {
        host: QtHost,
        order: Vec<SectionId>,
    }

    impl WindowHost for QtHarness {
        fn apply(&mut self, command: WindowCommand) {
            self.host.apply(command);
        }
    }

    impl WindowHarness for QtHarness {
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
            self.host.question_open()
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
        fn toast_lifetime(&self) -> Option<std::time::Duration> {
            self.host.toast_lifetime()
        }
        fn sidebar_order(&self) -> Vec<SectionId> {
            self.order.clone()
        }
    }

    fn app(localizer: &Rc<Localizer>) -> Rc<QtApp> {
        let services = Services::new(
            DrawnValues::DEFAULT,
            {
                let mut model = PreferencesModel::new(localizer);
                model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
                    .into_iter()
                    .collect();
                Rc::new(move || model.clone())
            },
            Rc::new(|_| Ok(())),
        );
        QtApp::for_services(&services, localizer)
    }

    support::qt_tests! {
    fn the_qt_window_conforms_to_the_window_contract() {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let window = NodeId::root(Surface::Preferences).child("window");
        let mut controller = WindowController::new(
            NoticesState::new(window.clone(), window.child("content"), true, false),
            SessionTerms::default(),
            Rc::new(Localizer::with_locale("en")),
        );
        let mut harness = QtHarness {
            host: QtHost::default(),
            order: app(&localizer).sections(),
        };
        assert_window_conforms(&mut controller, &mut harness);
    }

    fn the_qt_app_sends_changes_through_the_session_and_arms_its_timers() {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let window = NodeId::root(Surface::Preferences).child("window");
        let sent = Rc::new(RefCell::new(Vec::new()));
        let platform = Platform {
            after: Rc::new(|_, _| {}),
            copy: Rc::new(|_, kept| kept(true)),
            opener: Rc::new(UnsupportedOpener),
        };
        let app = QtApp::new(AppParts {
            notices: Rc::new(RefCell::new(NoticesState::new(
                window.clone(),
                window.child("content"),
                true,
                false,
            ))),
            terms: SessionTerms::default(),
            localizer,
            drawn: DrawnValues::DEFAULT,
            on_change: {
                let sent = Rc::clone(&sent);
                Rc::new(move |change| {
                    sent.borrow_mut().push(change);
                    Ok(())
                })
            },
            snapshot: {
                let model = PreferencesModel::new(&Localizer::with_locale("en"));
                Rc::new(move || model.clone())
            },
            pages: None,
            platform,
            run_action: None,
        });
        app.post(WindowInput::Open { page: None });
        assert!(app.host().visible());
        app.post(WindowInput::Submit(PreferencesChange::Relaunch));
        assert_eq!(*sent.borrow(), vec![PreferencesChange::Relaunch]);
        assert!(!app.host().armed().is_empty(), "the wait for the answer is a timer");
    }

    fn the_header_tiling_switch_is_a_search_hit() {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let app = app(&localizer);
        assert_tiling_search_hits_header(
            |text| app.search(text).into_iter().map(|hit| hit.anchor).collect(),
            &localizer,
        );
    }
    }
}

pub(super) use contract::TESTS;
