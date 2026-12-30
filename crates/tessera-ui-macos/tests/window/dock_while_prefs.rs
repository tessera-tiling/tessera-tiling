// SPDX-License-Identifier: GPL-3.0-or-later
//! While the Preferences window is on screen the app is a regular one (Dock icon, ⌘-Tab, app
//! menu); once it closes the app goes back to a menu-bar agent (`Accessory`).
//!
//! `harness = false`: the window only exists on the process main thread, which libtest never
//! gives a test. The window is made transparent and click-through before the run loop can draw
//! it. Needs a macOS session with a window server.
//!
//! What this does not prove: the Dock icon and ⌘-Tab entry themselves (a real session shows them).
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::spin;
    use std::cell::Cell;
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel, Welcome};
    use tessera_ui::{ActionBus, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    fn model() -> PreferencesModel {
        PreferencesModel::new(&Localizer::with_locale("en"))
    }

    pub fn main() {
        tessera_backend_test_support::live_session::needs_disposable_desktop("dock_while_prefs");
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        // The case needs the product policy: a shown window makes the app regular (Dock tile).
        tessera_ui_macos::set_shown_window_policy(NSApplicationActivationPolicy::Regular);
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let window = crate::common::present_invisibly(&adapter, mtm, SectionId::all()[0]);
        for _ in 0..6 {
            spin();
        }
        assert_eq!(
            app.activationPolicy(),
            NSApplicationActivationPolicy::Regular,
            "open Preferences: Dock icon and ⌘-Tab"
        );
        println!("test preferences_open_is_regular ... ok");

        window.close();
        spin();
        assert_eq!(
            app.activationPolicy(),
            NSApplicationActivationPolicy::Accessory,
            "closed Preferences: back to the menu-bar agent"
        );
        println!("test preferences_closed_is_accessory ... ok");

        the_first_window_comes_to_the_front(&app);
        one_press_asks_for_the_permission(mtm);
    }

    /// The window of the first start is brought to the front as Preferences is, not only
    /// ordered: a menu bar application that does not activate leaves it behind.
    fn the_first_window_comes_to_the_front(app: &NSApplication) {
        let pending = Rc::new(Cell::new(true));
        let read = Rc::clone(&pending);
        let asking = move || {
            let mut model = model();
            model.welcome = read.get().then_some(Welcome {
                start_at_login: Some(false),
                needs_permission: true,
                can_arrange: false,
            });
            model
        };
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            asking(),
            Rc::new(asking),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let fronted = Rc::new(Cell::new(0));
        let count = Rc::clone(&fronted);
        tessera_ui_macos::set_front_tap(Some(Rc::new(move |_| count.set(count.get() + 1))));
        adapter.activate_action(tessera_ui::PREFERENCES_ACTION);
        spin();
        assert_eq!(fronted.get(), 1, "the first window comes to the front");
        adapter.activate_action(tessera_ui::SESSION_CHANGED_ACTION);
        spin();
        assert_eq!(fronted.get(), 1, "a refresh never raises it");
        pending.set(false);
        adapter.activate_action(tessera_ui::SESSION_CHANGED_ACTION);
        spin();
        assert_eq!(
            app.activationPolicy(),
            NSApplicationActivationPolicy::Accessory,
            "answered: back to the menu-bar agent"
        );
        tessera_ui_macos::set_front_tap(None);
        println!("test the_first_window_comes_to_the_front ... ok");
    }

    /// Records what the window asks the system to open.
    #[derive(Default)]
    struct Panes(std::sync::Mutex<Vec<tessera_ui::OpenTarget>>);

    impl tessera_ui::Opener for Panes {
        fn open(&self, request: tessera_ui::OpenRequest) -> Result<(), tessera_ui::OpenError> {
            self.0.lock().unwrap().push(request.target);
            Ok(())
        }
    }

    #[derive(Default)]
    struct Grant {
        given: Cell<bool>,
        requests: Cell<u32>,
    }

    impl tessera_ui::preferences::pages::permission::PermissionProbe for Grant {
        fn is_trusted(&self) -> bool {
            self.given.get()
        }

        fn is_trusted_prompting(&self) -> bool {
            self.requests.set(self.requests.get() + 1);
            self.given.get()
        }
    }

    /// "Give permission…" asks the system in one press: no Preferences window opens, the card
    /// says what to do, and the grant alone turns the button into "Arrange my windows".
    fn one_press_asks_for_the_permission(mtm: MainThreadMarker) {
        let given = Rc::new(Grant::default());
        let read = Rc::clone(&given);
        let asking = move || {
            let mut model = model();
            model.welcome = Some(Welcome {
                start_at_login: Some(false),
                needs_permission: !read.given.get(),
                can_arrange: read.given.get(),
            });
            model
        };
        let adapter = AppKitRuntimeAdapter::new();
        let panes = Rc::new(Panes::default());
        adapter.set_opener(panes.clone());
        adapter.set_accessibility_probe_for_test(given.clone());
        adapter.configure_preferences(
            asking(),
            Rc::new(asking),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        adapter.activate_action(tessera_ui::PREFERENCES_ACTION);
        let shown = crate::common::shown_windows(mtm);
        let [window] = shown.as_slice() else {
            panic!("only the first window is open: {}", shown.len());
        };
        crate::common::make_invisible(window);
        spin();
        let content = window.contentView().expect("the window has content");
        let words = Localizer::with_locale("en");
        let button = |id: &str| crate::common::titled(&content, &words.text(id));
        let login = button("ui-welcome-login").expect("the login choice");
        let choice = login.convertRect_toView(login.bounds(), Some(&content));
        assert!(
            login.enclosingScrollView().is_none(),
            "the login choice never scrolls"
        );
        assert!(
            choice.origin.y >= 0.0
                && choice.origin.y + choice.size.height <= content.bounds().size.height,
            "{choice:?}"
        );
        let ask = button("ui-welcome-permission").expect("the button that asks");
        // SAFETY: the run loop owns the main thread; performClick takes no sender.
        unsafe { ask.performClick(None) };
        crate::common::spin_for(0.3);
        assert_eq!(given.requests.get(), 1, "the press asks for access once");
        let expected_pane = tessera_ui::OpenTarget::Url(
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
                .to_owned(),
        );
        assert_eq!(
            panes.0.lock().unwrap().as_slice(),
            std::slice::from_ref(&expected_pane),
            "the first press opens the settings pane"
        );
        assert_eq!(
            crate::common::shown_windows(mtm).len(),
            1,
            "Preferences stays closed"
        );
        let hint = words.text("ui-welcome-missing-asked");
        assert!(crate::common::find_text(&content, &hint).is_some());
        let ask = button("ui-welcome-permission").expect("permission is still missing");
        // SAFETY: the run loop owns the main thread; performClick takes no sender.
        unsafe { ask.performClick(None) };
        assert_eq!(given.requests.get(), 1, "the second press does not prompt");
        assert_eq!(
            panes.0.lock().unwrap().as_slice(),
            [expected_pane.clone(), expected_pane],
            "the second press reopens the same settings pane"
        );

        given.given.set(true);
        adapter.activate_action(tessera_ui::SESSION_CHANGED_ACTION);
        spin();
        assert!(crate::common::find_text(&content, &hint).is_none());
        assert!(button("ui-welcome-arrange").is_some_and(|main| main.isEnabled()));
        crate::common::close_all(mtm);
        println!("test one_press_asks_for_the_permission ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
