// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout previews follow the current user or system accent in both appearances.
//! Compare the visible gradients with pixels sampled from the neutral artwork.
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

    /// Opens the Layouts page and compares its visible gradients with the neutral artwork.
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
            let [r, g, b] = accent(dark);
            let drawn = model().drawn.with_accent(PreviewColor(r, g, b));
            let palette = if dark {
                drawn.dark.preview
            } else {
                drawn.light.preview
            };
            let node = tessera_ui::preferences::pages::previews::layout_preview(
                &tessera_ui::toolkit::id::NodeId::root(
                    tessera_ui::toolkit::id::Surface::Preferences,
                ),
                "test",
                tessera_core::layout::LayoutId::Tall,
                &drawn,
            );
            let plan = tessera_ui::preferences::pages::previews::picture_plan_settled(
                &node.preview.expect("preview frame"),
                &drawn,
                160.0,
                100.0,
            )
            .expect("preview plan");
            let main = plan
                .windows
                .iter()
                .find(|window| window.fill == tessera_ui::preview::PaletteRole::AccentFill)
                .expect("main window");
            let expected = plan
                .artwork(&palette)
                .raster(160, 100)
                .expect("neutral artwork");
            let rect = main.body.rect;
            let wanted: Vec<_> = [0.25, 0.35, 0.45, 0.55, 0.65, 0.75]
                .into_iter()
                .map(|fraction| {
                    let x = (plan.fit.left + (rect.x + rect.width * 0.5) * plan.fit.scale) as usize;
                    let y = (plan.fit.top + (rect.y + rect.height * fraction) * plan.fit.scale)
                        as usize;
                    let offset = (y * 160 + x) * 4;
                    PreviewColor(
                        expected.rgba[offset],
                        expected.rgba[offset + 1],
                        expected.rgba[offset + 2],
                    )
                })
                .collect();
            let matching = || {
                let mut found = Vec::new();
                pictures(&content, &mut found);
                let accented = found
                    .iter()
                    .filter(|view| wanted.iter().any(|color| shows(view, *color)))
                    .count();
                (accented, found.len())
            };
            // The pictures of the new appearance are prepared after the window took it.
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            let (mut accented, mut all) = matching();
            while accented < 2 && std::time::Instant::now() < deadline {
                spin();
                (accented, all) = matching();
            }
            assert!(
                accented >= 2,
                "dark={dark}: {accented} of {all} pictures match the neutral accent gradient {wanted:?}"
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
        check(adapter, mtm, || {}, |_| ORANGE);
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
            |_| ORANGE,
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
            |_| {
                // The swatch of a window that follows the system shows the accent it reported.
                tessera_ui::accent::parse_hex_rgb(&tessera_ui::accent::swatch_hex(true, ""))
                    .expect("the window reported the system accent")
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
