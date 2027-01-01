// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! The window contract of the AppKit window: the scripted scenario of the kit runs against the
//! native window (sidebar, sheet, toast, timers), and its observations must equal the
//! reference's. A window that restates a core value (the toast lifetime, the section order)
//! fails the step that sees it.
//!
//! A case of `native_views` (`harness = false`): the window only exists on the process main
//! thread; it needs a macOS session.

use crate::common;

use std::rc::Rc;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSWindowWillMiniaturizeNotification,
};
use objc2_foundation::NSNotificationCenter;
use tessera_ui::SectionId;
use tessera_ui::preferences::window_controller::{
    TimerId, WindowCommand, WindowController, WindowHost,
};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui_macos::MacHarness;
use tessera_ui_test_support::conformance::{WindowHarness, assert_window_conforms};

fn harness() -> MacHarness {
    let model = || common::mac_model(&tessera_i18n::Localizer::with_locale("en"));
    MacHarness::new(Rc::new(model), Rc::new(|_| Ok(()))).invisible()
}

/// The native window, with one core value restated when a flag asks for it, as a provider that
/// kept its own rule would.
struct Mutated {
    inner: MacHarness,
    toast_lifetime: bool,
    section_order: bool,
}

impl WindowHost for Mutated {
    fn apply(&mut self, command: WindowCommand) {
        let command = match command {
            WindowCommand::ArmTimer(id, _) if self.toast_lifetime => {
                WindowCommand::ArmTimer(id, Duration::from_secs(1))
            }
            other => other,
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
    fn toast_lifetime(&self) -> Option<Duration> {
        self.inner.toast_lifetime()
    }
    fn sidebar_order(&self) -> Vec<SectionId> {
        let mut order = self.inner.sidebar_order();
        if self.section_order {
            order.reverse();
        }
        order
    }
}

fn the_native_window_conforms() {
    let mut host = Mutated {
        inner: harness(),
        toast_lifetime: false,
        section_order: false,
    };
    let mut window: WindowController = host.inner.controller();
    assert_window_conforms(&mut window, &mut host);
}

fn a_window_that_restates_a_core_value_fails_the_kit() {
    for (toast_lifetime, section_order) in [(true, false), (false, true)] {
        let mut host = Mutated {
            inner: harness(),
            toast_lifetime,
            section_order,
        };
        let mut window = host.inner.controller();
        let expected = if toast_lifetime {
            "step `saved toast` failed: toast lifetime"
        } else {
            "step `open` failed: sidebar order"
        };
        tessera_ui_test_support::expect_refusal(expected, || {
            assert_window_conforms(&mut window, &mut host);
        });
        common::close_all(MainThreadMarker::new().expect("the runner owns the main thread"));
    }
}

/// The sheet of the question comes each time the window asks, however the last one ended.
fn a_question_opens_again_after_each_way_to_close() {
    use tessera_ui::preferences::pages::dialogs::DialogRequest;
    use tessera_ui::preferences::window_controller::WindowInput;
    let harness = harness();
    let words = tessera_i18n::Localizer::with_locale("en");
    harness.post(WindowInput::Open { page: None });
    common::spin();
    let window = harness.window().expect("open window");
    for way in [
        None,
        Some(tessera_i18n::ids::UI_RESET_LAYOUTS_CANCEL),
        Some(tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM),
        None,
    ] {
        harness.post(WindowInput::Ask {
            request: DialogRequest::ResetLayouts,
            focus_return: None,
        });
        common::spin();
        let sheet = window
            .attachedSheet()
            .unwrap_or_else(|| panic!("no sheet before the end by {way:?}"));
        common::make_invisible(&sheet);
        if let Some(button) = way {
            let content = sheet.contentView().expect("the sheet has content");
            let button = common::titled(&content, &words.text(button.as_str()))
                .unwrap_or_else(|| panic!("no button {button:?}"));
            // SAFETY: a press without a sender, on the main thread.
            unsafe { button.performClick(None) };
        } else {
            harness.post(WindowInput::Escape);
        }
        common::spin();
        assert!(!harness.question_open(), "open after {way:?}");
        assert!(window.attachedSheet().is_none(), "sheet after {way:?}");
    }
    window.close();
    common::spin();
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let results = [
        common::run_case(
            mtm,
            "the_native_window_conforms",
            the_native_window_conforms,
        ),
        common::run_case(
            mtm,
            "a_window_that_restates_a_core_value_fails_the_kit",
            a_window_that_restates_a_core_value_fails_the_kit,
        ),
        common::run_case(
            mtm,
            "a_question_opens_again_after_each_way_to_close",
            a_question_opens_again_after_each_way_to_close,
        ),
    ];
    common::finish(&results);
}

/// The tray opens Preferences again while its window is in the Dock: the same window comes back
/// with its page.
pub fn a_window_in_the_dock_comes_back_with_its_page() {
    tessera_backend_test_support::live_session::needs_disposable_desktop(
        "a_window_in_the_dock_comes_back_with_its_page",
    );
    use tessera_ui::preferences::window_controller::WindowInput;
    let mtm = MainThreadMarker::new().expect("main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let harness = harness();
    harness.post(WindowInput::Width(1200));
    harness.post(WindowInput::Open {
        page: Some("about".into()),
    });
    common::spin();
    let window = harness.window().expect("open window");
    window.miniaturize(None);
    for _ in 0..100 {
        if window.isMiniaturized() {
            break;
        }
        common::spin();
    }
    assert!(window.isMiniaturized(), "the window is in the Dock");
    harness.post(WindowInput::Open { page: None });
    for _ in 0..100 {
        common::spin();
        if !window.isMiniaturized() && harness.visible() {
            break;
        }
    }
    assert_eq!(harness.window().as_ref(), Some(&window));
    assert_eq!(harness.section(), Some(SectionId::About));
    assert!(harness.visible());
    window.close();
    common::spin();
}

/// The app is hidden and Preferences are asked for: the same window comes back with its page.
pub fn a_hidden_app_comes_back_with_its_page() {
    tessera_backend_test_support::live_session::needs_disposable_desktop(
        "a_hidden_app_comes_back_with_its_page",
    );
    use tessera_ui::preferences::window_controller::WindowInput;
    let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main thread"));
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let harness = harness();
    harness.post(WindowInput::Width(1200));
    harness.post(WindowInput::Open {
        page: Some("about".into()),
    });
    common::spin();
    let window = harness.window().expect("open window");
    app.hide(None);
    common::wait_until("the app hides its window", || {
        app.isHidden() && !window.isVisible()
    });
    harness.post(WindowInput::Open { page: None });
    assert_eq!(harness.window().as_ref(), Some(&window), "a new window");
    common::wait_until("the window comes back", || harness.visible());
    assert_eq!(harness.section(), Some(SectionId::About));
    assert!(!app.isHidden(), "the window shows the app");
    window.close();
    common::spin();
}

/// The person closes Preferences and hides the app at once: the next window has the first page.
pub fn a_window_closed_before_the_app_hides_opens_on_the_first_page() {
    tessera_backend_test_support::live_session::needs_disposable_desktop(
        "a_window_closed_before_the_app_hides_opens_on_the_first_page",
    );
    use tessera_ui::preferences::window_controller::WindowInput;
    let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main thread"));
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let harness = harness();
    harness.post(WindowInput::Width(1200));
    harness.post(WindowInput::Open {
        page: Some("about".into()),
    });
    common::spin();
    harness.window().expect("open window").close();
    app.hide(None);
    common::wait_until("the app hides", || app.isHidden());
    common::wait_until("the closed window is released", || {
        harness.window().is_none()
    });
    harness.post(WindowInput::Open { page: None });
    common::wait_until("a window opens", || harness.visible());
    assert_eq!(harness.section(), Some(SectionId::Session));
    assert!(!app.isHidden(), "the window shows the app");
    harness.window().expect("open window").close();
    common::spin();
}

/// The window changes its form while a question is open: the new window shows the question.
pub fn a_question_stays_open_when_the_form_changes() {
    use tessera_ui::preferences::pages::dialogs::DialogRequest;
    use tessera_ui::preferences::window_controller::WindowInput;
    let mtm = MainThreadMarker::new().expect("main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let harness = harness();
    harness.post(WindowInput::Width(1200));
    harness.post(WindowInput::Open { page: None });
    common::spin();
    harness.post(WindowInput::Ask {
        request: DialogRequest::ResetLayouts,
        focus_return: None,
    });
    common::spin();
    let wide = harness.window().expect("open window");
    assert!(wide.attachedSheet().is_some(), "the question is a sheet");
    harness.post(WindowInput::Width(430));
    common::spin();
    let narrow = harness.window().expect("rebuilt window");
    assert!(harness.narrow());
    assert_ne!(narrow, wide);
    assert!(harness.question_open());
    assert!(narrow.attachedSheet().is_some(), "the question came along");
    harness.post(WindowInput::Escape);
    common::spin();
    assert!(!harness.question_open());
    narrow.close();
    common::spin();
}

/// The hits are a panel that can take the keyboard: they go before the window closes, so the
/// keyboard never goes to a list without its window, also not when the window opens again.
///
/// Without the repair the list takes the keyboard here, so nobody may work at the Mac.
pub fn a_closed_window_takes_its_search_hits_along() {
    tessera_backend_test_support::live_session::needs_disposable_desktop(
        "a_closed_window_takes_its_search_hits_along",
    );
    use tessera_ui::preferences::window_controller::WindowInput;
    let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main thread"));
    let shown = || app.windows().iter().filter(|it| it.isVisible()).count();
    let title = SectionId::Mouse.title(&tessera_i18n::Localizer::with_locale("en"));
    let harness = harness();
    let before = shown();
    harness.post(WindowInput::Width(1200));
    harness.post(WindowInput::Open { page: None });
    common::spin();
    harness.search_for(&title);
    assert!(harness.has_search_hit());
    harness.window().expect("open window").close();
    // At once: the program drops a closed window a moment later, and its list with it.
    let closed = (shown().saturating_sub(before), app.keyWindow());
    harness.post(WindowInput::Open { page: None });
    common::spin();
    let window = harness.window().expect("window opened again");
    let opened = (harness.has_search_hit(), app.keyWindow());
    // All of it, before the first check stops the case: a red run says what a person meets.
    eprintln!("windows left and key window after closing: {closed:?}");
    eprintln!("hits shown and key window after opening again: {opened:?}, window: {window:?}");
    assert_eq!(closed, (0, None), "the list stays after its window");
    assert!(!opened.0, "the old hits are back");
    assert!(
        opened.1.is_none_or(|key| key == window),
        "the list keeps the keyboard"
    );
    harness.search_for(&title);
    assert!(harness.has_search_hit(), "the search works again");
    window.close();
    common::spin();
}

pub fn pro_pages_follow_the_license_in_an_open_window() {
    use tessera_ui::preferences::window_controller::WindowInput;
    use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};
    let mtm = MainThreadMarker::new().expect("main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let sections = register();
    let words = tessera_i18n::Localizer::with_locale("en");
    let held = Rc::new(std::cell::RefCell::new(common::mac_model(&words)));
    let pages = update(&mut held.borrow_mut(), false);
    let activate = pages[0].0;
    let sync = pages[1].0;
    let read = held.clone();
    let harness = MacHarness::with_sections(
        Rc::new(move || read.borrow().clone()),
        Rc::new(|_| Ok(())),
        sections,
    );
    harness.post(WindowInput::Width(1200));
    harness.post(WindowInput::Open {
        page: Some("about".into()),
    });
    common::spin();
    let window = harness.window().expect("open window");
    window.makeKeyAndOrderFront(None);
    common::spin();
    harness.search_for(&sync.title(&words));
    assert!(!harness.has_search_hit());
    for active in [true, false] {
        let expected = update(&mut held.borrow_mut(), active);
        harness.post(WindowInput::ModelChanged);
        common::spin();
        let shown = if active { SectionId::About } else { activate };
        assert_eq!(harness.section(), Some(shown));
        assert_eq!(window.title().to_string(), shown.title(&words));
        assert_eq!(harness.has_search_hit(), active);
        for (section, visible) in expected {
            assert_eq!(harness.sidebar_order().contains(&section), visible);
        }
        if active {
            harness.post(WindowInput::SectionPicked(sync));
            common::spin();
            assert_eq!(window.title().to_string(), sync.title(&words));
            harness.search_for(&sync.title(&words));
            assert!(harness.has_search_hit());
            // `orderOut` alone posts nothing; a window on its way to the Dock says so first.
            // SAFETY: the name is an AppKit constant and the object is the live window.
            unsafe {
                NSNotificationCenter::defaultCenter().postNotificationName_object(
                    NSWindowWillMiniaturizeNotification,
                    Some(&window),
                );
            }
            let gone = !harness.has_search_hit();
            // A list that stays would take the keyboard of the person when the window goes.
            harness.search_for("");
            assert!(gone, "the list goes before its window");
            window.orderOut(None);
            common::spin();
            assert!(!window.isKeyWindow());
        } else {
            assert_eq!(
                harness.focused(),
                Some(tessera_ui::preferences::pages::nav::item_id(activate))
            );
            assert!(!window.isKeyWindow());
            assert!(!window.isVisible());
            window.makeKeyAndOrderFront(None);
            common::spin();
        }
    }

    harness.post(WindowInput::Width(430));
    common::spin();
    assert!(harness.narrow());
    for active in [true, false] {
        let expected = update(&mut held.borrow_mut(), active);
        harness.post(WindowInput::ModelChanged);
        common::spin();
        let items = harness.picker_items();
        for (section, visible) in expected {
            assert_eq!(items.contains(&section.title(&words)), visible);
        }
        assert_eq!(harness.section(), Some(activate));
        if active {
            harness.post(WindowInput::SectionPicked(sync));
            assert_eq!(harness.section(), Some(sync));
        }
    }
    harness.window().expect("compact window").close();
    common::spin();
}
