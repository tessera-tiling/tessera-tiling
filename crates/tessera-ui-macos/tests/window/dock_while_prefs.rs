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
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
