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
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    use tessera_i18n::Localizer;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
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
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
