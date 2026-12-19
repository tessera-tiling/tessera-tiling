// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout pictures of the Layouts page (the big sample and the thumbnails of the cycle) are
//! drawn in the accent in force, not in the accent the drawn values were built with: the views of
//! the open window, read back from a bitmap in both themes, show the accent the core paints and
//! never the unaccented one. One case puts an orange user accent in force the way the application
//! does (`notify_accent`); the other follows the system accent the provider reports.
//!
//! `harness = false`: the page is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it, and closed at
//! the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{run_case, settle, spin};
    use std::rc::Rc;
    use std::time::Duration;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSApplication, NSApplicationActivationPolicy,
    };
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::preview::PreviewColor;
    use tessera_ui::{PreferencesHost, Timers};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// The orange the user picks.
    const ORANGE: [u8; 3] = [0xff, 0x80, 0x00];

    fn model() -> PreferencesModel {
        crate::common::mac_model(&Localizer::with_locale("en"))
    }

    use crate::common::{pictures, shows};

    /// Opens the Layouts page and checks, in both themes, that the layout pictures fill their
    /// first window with `accent(dark)` and never with the unaccented fill of the model.
    fn check(
        adapter: &AppKitRuntimeAdapter,
        mtm: MainThreadMarker,
        opened: impl FnOnce(),
        accent: impl Fn(bool) -> [u8; 3],
    ) {
        adapter.once_after(Duration::ZERO, Box::new(|| {}));
        spin();
        let window = crate::common::present_invisibly(adapter, mtm, SectionId::Layouts);
        settle(&window);
        opened();
        settle(&window);
        let content = window.contentView().expect("the window has content");
        // SAFETY: the appearance name statics are valid on macOS.
        let themes = unsafe {
            [
                (NSAppearanceNameAqua, false),
                (NSAppearanceNameDarkAqua, true),
            ]
        };
        for (name, dark) in themes {
            let appearance = NSAppearance::appearanceNamed(name).expect("system appearance");
            window.setAppearance(Some(&appearance));
            settle(&window);
            let unaccented = if dark {
                model().drawn.dark.preview.accent.fill
            } else {
                model().drawn.light.preview.accent.fill
            };
            let [r, g, b] = accent(dark);
            let wanted = PreviewColor(r, g, b);
            assert_ne!(
                wanted, unaccented,
                "the accent must differ for this test to bite"
            );
            let mut found = Vec::new();
            pictures(&content, &mut found);
            let unaccented_pictures = found.iter().filter(|view| shows(view, unaccented)).count();
            let accented_pictures = found.iter().filter(|view| shows(view, wanted)).count();
            assert_eq!(
                unaccented_pictures, 0,
                "dark={dark}: {unaccented_pictures} pictures paint the unaccented fill {unaccented:?}"
            );
            // The big sample and at least one thumbnail of the cycle.
            assert!(
                accented_pictures >= 2,
                "dark={dark}: {accented_pictures} of {} pictures paint the accent {wanted:?}",
                found.len()
            );
        }
        window.close();
    }

    /// An orange user accent in force: the pictures are orange, legible in each theme.
    fn the_layout_pictures_take_the_user_accent(
        adapter: &AppKitRuntimeAdapter,
        mtm: MainThreadMarker,
    ) {
        tessera_ui::plugin::notify_accent(Some(ORANGE));
        check(
            adapter,
            mtm,
            || {},
            |dark| tessera_ui::accent::painted_accent(ORANGE, dark),
        );
        tessera_ui::plugin::notify_accent(None);
    }

    /// The user picks an orange accent while the window is open: the pictures it shows repaint.
    fn the_open_pictures_follow_a_new_accent(
        adapter: &AppKitRuntimeAdapter,
        mtm: MainThreadMarker,
    ) {
        tessera_ui::plugin::notify_accent(None);
        check(
            adapter,
            mtm,
            || tessera_ui::plugin::notify_accent(Some(ORANGE)),
            |dark| tessera_ui::accent::painted_accent(ORANGE, dark),
        );
        tessera_ui::plugin::notify_accent(None);
    }

    /// No user accent: the pictures take the system accent the window reported.
    fn the_layout_pictures_take_the_system_accent(
        adapter: &AppKitRuntimeAdapter,
        mtm: MainThreadMarker,
    ) {
        tessera_ui::plugin::notify_accent(None);
        check(
            adapter,
            mtm,
            || {},
            |dark| {
                // The swatch of a window that follows the system shows the accent it reported.
                let reported =
                    tessera_ui::accent::parse_hex_rgb(&tessera_ui::accent::swatch_hex(true, ""))
                        .expect("the window reported the system accent");
                tessera_ui::accent::painted_accent(reported, dark)
            },
        );
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let user = "the_layout_pictures_take_the_user_accent";
        let system = "the_layout_pictures_take_the_system_accent";
        let ok_user = run_case(mtm, user, || {
            the_layout_pictures_take_the_user_accent(&adapter, mtm);
        });
        let ok_system = run_case(mtm, system, || {
            the_layout_pictures_take_the_system_accent(&adapter, mtm);
        });
        let live = "the_open_pictures_follow_a_new_accent";
        let ok_live = run_case(mtm, live, || {
            the_open_pictures_follow_a_new_accent(&adapter, mtm);
        });
        assert!(
            ok_user && ok_system && ok_live,
            "failed tests: [{user:?}, {system:?}, {live:?}]"
        );
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
