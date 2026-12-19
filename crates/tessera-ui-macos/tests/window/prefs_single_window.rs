// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences window is one window for as long as it stays open.
//! A reload, a monitor change or the first look at the session rebuilds it in place, a second
//! launch or a Finder reopen brings it forward: none of them may put a second window on screen
//! or swap the one the user sees for another, and the window stays inside a display.
//!
//! `harness = false`: the window only exists on the process main thread. It is made transparent
//! and click-through before the run loop can draw it and closed at the end. Needs a macOS
//! session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::spin_for;
    use std::cell::Cell;
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, msg_send};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSButton, NSTextField, NSView, NSWindow,
        NSWindowStyleMask,
    };
    use objc2_foundation::{NSNotification, NSRect, NSString};
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// The Rules page lists `rules` floating rules, so a reload that adds one changes its text.
    fn model(rules: usize) -> PreferencesModel {
        let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
        model.floating.applications = (0..rules)
            .map(|rule| tessera_settings::FloatingBundle {
                bundle_id: format!("com.example.rule{rule}"),
                window_titles: Vec::new(),
                enabled: true,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            })
            .collect();
        model
    }

    /// Whether a text field under `view` shows `text`.
    fn shows(view: &NSView, text: &str) -> bool {
        view.downcast_ref::<NSTextField>()
            .is_some_and(|label| label.stringValue().to_string().contains(text))
            || view.subviews().iter().any(|child| shows(&child, text))
    }

    /// The titled windows of the process that are on screen.
    fn shown(app: &NSApplication) -> Vec<Retained<NSWindow>> {
        app.windows()
            .into_iter()
            .filter(|window| {
                window.isVisible() && window.styleMask().contains(NSWindowStyleMask::Titled)
            })
            .collect()
    }

    /// The one preferences window; fails the run when there are none or several.
    fn only(app: &NSApplication, when: &str) -> Retained<NSWindow> {
        let mut windows = shown(app);
        assert_eq!(windows.len(), 1, "{when}: one preferences window on screen");
        windows.remove(0)
    }

    /// How many views of the window's title bar sit in its accessories (the organization strip).
    fn accessories(window: &NSWindow) -> usize {
        window.titlebarAccessoryViewControllers().len()
    }

    /// How many child windows (the search hits) hang from the window.
    fn children(window: &NSWindow) -> usize {
        window.childWindows().map_or(0, |all| all.len())
    }

    /// The first view under `view` that satisfies `matches`.
    fn find(view: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
        crate::common::find_any(view, matches)
    }

    /// The search box of the window; it lives in the sidebar, above the list of pages.
    fn search_of(window: &NSWindow) -> Retained<NSTextField> {
        let placeholder = Localizer::with_locale("en").text("ui-nav-search-placeholder");
        let content = window.contentView().expect("the window has content");
        find(&content, &|view| {
            view.downcast_ref::<NSTextField>().is_some_and(|field| {
                field
                    .placeholderString()
                    .is_some_and(|text| text.to_string() == placeholder)
            })
        })
        .and_then(|view| view.downcast::<NSTextField>().ok())
        .expect("the window has its search")
    }

    /// Types `query` in the window's search, as a reader does.
    fn type_query(window: &NSWindow, query: &str) {
        let field = search_of(window);
        field.setStringValue(&NSString::from_str(query));
        let delegate = field.delegate().expect("the search has a delegate");
        // SAFETY: the notification names the field it comes from; the delegate of the search
        // answers `controlTextDidChange:` with it, as AppKit sends it after a keystroke.
        let _: () = unsafe {
            let edit = NSNotification::notificationWithName_object(
                &NSString::from_str("NSControlTextDidChangeNotification"),
                Some(&field),
            );
            msg_send![&*delegate, controlTextDidChange: &*edit]
        };
    }

    /// What one case holds: the adapter of the application, the number of floating rules its
    /// model lists, and the Rules page open as a first launch leaves it. A case launches its
    /// own, so none depends on another.
    struct Launch {
        adapter: AppKitRuntimeAdapter,
        rules: Rc<Cell<usize>>,
        app: Retained<NSApplication>,
        window: Retained<NSWindow>,
        number: isize,
        frame: NSRect,
    }

    fn launch(app: &Retained<NSApplication>) -> Launch {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let rules = Rc::new(Cell::new(0));
        adapter.configure_preferences(
            model(0),
            Rc::new({
                let rules = Rc::clone(&rules);
                move || model(rules.get())
            }),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Rules));
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the window did not open: {failures:?}");
        let window = only(app, "after the launch");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        let number = window.windowNumber();
        let frame = window.frame();
        spin_for(0.3);
        Launch {
            adapter,
            rules,
            app: Retained::clone(app),
            window,
            number,
            frame,
        }
    }

    /// Runs the reload action: the first observation of the session, a monitor change and a
    /// reload all end in it.
    fn reload(launch: &Launch) {
        launch
            .adapter
            .activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION);
        spin_for(0.3);
    }

    /// The window shows the new model without being replaced.
    fn preferences_reload_keeps_the_window(launch: &Launch) {
        let content = launch
            .window
            .contentViewController()
            .expect("the window has content");
        let accessories_at_launch = accessories(&launch.window);
        let level = launch.window.level();
        for round in 0..3 {
            launch.rules.set(round + 1);
            reload(launch);
            let now = only(&launch.app, &format!("after reload {round}"));
            assert_eq!(
                now.windowNumber(),
                launch.number,
                "reload {round}: the window on screen is still the first one"
            );
            assert_eq!(now.frame(), launch.frame, "reload {round}: it did not move");
            let rule = format!("com.example.rule{round}");
            assert!(
                shows(&now.contentView().expect("the window has content"), &rule),
                "reload {round}: the window shows the new rule \"{rule}\""
            );
            // The controller owns the reload (a model change realizes the page in place), so the
            // window keeps its content and the new rule is drawn into it.
            let kept = now.contentViewController().expect("the window has content");
            assert!(
                std::ptr::eq(&*kept, &*content),
                "reload {round}: the window content is updated in place"
            );
            assert_eq!(
                accessories(&now),
                accessories_at_launch,
                "reload {round}: the title bar keeps its accessories, none doubled or lost"
            );
            assert_eq!(now.level(), level, "reload {round}: the level stayed");
            let responder = now.firstResponder();
            assert!(
                responder.is_some_and(|responder| {
                    !std::ptr::eq(
                        Retained::as_ptr(&responder).cast::<()>(),
                        Retained::as_ptr(&now).cast::<()>(),
                    )
                }),
                "reload {round}: the keyboard is in a control of the new page, not in the window"
            );
        }
    }

    /// The hits of the search hang from the window as a child panel: a reload that is open
    /// under them takes them away with the old page, whose actions they hold.
    fn preferences_reload_takes_the_search_hits_away(launch: &Launch) {
        launch.rules.set(10);
        type_query(&launch.window, "layout");
        assert!(
            children(&launch.window) > 0,
            "\"layout\" lists hits under the search"
        );
        reload(launch);
        let now = only(&launch.app, "after a reload with the search open");
        assert_eq!(
            now.windowNumber(),
            launch.number,
            "the search case: same window"
        );
        assert_eq!(
            children(&now),
            0,
            "a reload takes the hit list of the old page away"
        );
    }

    /// The confirmation of "Restore layouts" is a sheet of the window: a reload meets it
    /// open, waits, and updates the page in place when the answer closes it.
    fn preferences_reload_waits_for_the_reset_sheet(launch: &Launch) {
        let now = &launch.window;
        launch.rules.set(10);
        launch
            .adapter
            .activate_action(tessera_ui::RESET_LAYOUTS_ACTION);
        spin_for(0.5);
        let sheet = now.attachedSheet().expect("the reset asks in a sheet");
        sheet.setAlphaValue(0.0);
        sheet.setIgnoresMouseEvents(true);
        let before = now.contentViewController().expect("the window has content");
        launch.rules.set(11);
        reload(launch);
        assert_eq!(
            shown(&launch.app).len(),
            2,
            "after a reload under the sheet: the window and its sheet, no second window"
        );
        assert!(
            now.attachedSheet()
                .is_some_and(|attached| std::ptr::eq(&*attached, &*sheet)),
            "a reload leaves the sheet it met on the window"
        );
        assert!(
            std::ptr::eq(
                &*now.contentViewController().expect("the window has content"),
                &*before
            ),
            "the page waits for the sheet: its answer acts on this page"
        );
        // The reader answers with the Cancel button the question declares; ending the sheet
        // from outside would skip the answer the waiting reload hangs on.
        let cancel = Localizer::with_locale("en").text("ui-reset-layouts-cancel");
        let button = find(
            &sheet.contentView().expect("the sheet has content"),
            &|view| {
                view.downcast_ref::<NSButton>()
                    .is_some_and(|button| button.title().to_string() == cancel)
            },
        )
        .and_then(|view| view.downcast::<NSButton>().ok())
        .unwrap_or_else(|| panic!("the question offers no \"{cancel}\""));
        // SAFETY: a button of the question, on the main thread; its action is the question's own.
        unsafe { button.performClick(None) };
        spin_for(0.3);
        let done = only(&launch.app, "after the sheet closed");
        assert_eq!(
            done.windowNumber(),
            launch.number,
            "the sheet case: same window"
        );
        assert!(done.attachedSheet().is_none(), "the sheet is gone");
        assert!(
            std::ptr::eq(
                &*done
                    .contentViewController()
                    .expect("the window has content"),
                &*before
            ),
            "the answer lets the waiting reload update the page in place"
        );
        // The reset question belongs to another page; the Rules page, opened again, reads the
        // reloaded session.
        launch
            .adapter
            .activate_action(&preferences_page_action(SectionId::Rules));
        spin_for(0.3);
        let rules = only(&launch.app, "after the Rules page is opened again");
        assert!(
            shows(
                &rules.contentView().expect("the window has content"),
                "com.example.rule10"
            ),
            "the page shows the reloaded model"
        );
    }

    /// A second launch and a Finder reopen both run the preferences action again.
    fn preferences_second_launch_keeps_the_window(launch: &Launch) {
        for again in ["second launch", "reopen"] {
            launch
                .adapter
                .activate_action(tessera_ui::PREFERENCES_ACTION);
            spin_for(0.3);
            let now = only(&launch.app, again);
            assert_eq!(now.windowNumber(), launch.number, "{again}: same window");
        }
    }

    /// Closed by the user, a reopen shows exactly one window again.
    fn preferences_reopen_shows_one_window(launch: &Launch) {
        launch.window.close();
        spin_for(0.3);
        assert!(shown(&launch.app).is_empty(), "the close left no window");
        launch
            .adapter
            .activate_action(tessera_ui::PREFERENCES_ACTION);
        spin_for(0.3);
        let reopened = only(&launch.app, "after the reopen");
        reopened.setAlphaValue(0.0);
        reopened.setIgnoresMouseEvents(true);
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        type Case = (&'static str, fn(&Launch));
        let cases: [Case; 5] = [
            (
                "preferences_reload_keeps_the_window",
                preferences_reload_keeps_the_window,
            ),
            (
                "preferences_reload_takes_the_search_hits_away",
                preferences_reload_takes_the_search_hits_away,
            ),
            (
                "preferences_reload_waits_for_the_reset_sheet",
                preferences_reload_waits_for_the_reset_sheet,
            ),
            (
                "preferences_second_launch_keeps_the_window",
                preferences_second_launch_keeps_the_window,
            ),
            (
                "preferences_reopen_shows_one_window",
                preferences_reopen_shows_one_window,
            ),
        ];
        for (name, run) in cases {
            let launched = launch(&app);
            run(&launched);
            for window in shown(&app) {
                window.close();
            }
            spin_for(0.1);
            println!("test {name} ... ok");
        }
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
