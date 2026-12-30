// SPDX-License-Identifier: GPL-3.0-or-later
//! Compare the Mouse page diagrams with the neutral artwork in both appearances.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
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
    use tessera_ui::preview::artwork::{Artwork, Diagram, Playback};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::{PreferencesHost, Timers};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    fn model() -> PreferencesModel {
        crate::common::mac_model(&Localizer::with_locale("en"))
    }

    fn diagrams_match_artwork(adapter: &AppKitRuntimeAdapter, mtm: MainThreadMarker) {
        adapter.once_after(Duration::ZERO, Box::new(|| {}));
        crate::common::spin();
        let window = crate::common::present_invisibly(adapter, mtm, SectionId::Mouse);
        crate::common::settle(&window);
        let content = window.contentView().expect("window content");
        let mut pictures = Vec::new();
        crate::common::pictures(&content, &mut pictures);
        assert_eq!(pictures.len(), 4, "Mouse page diagrams");
        // SAFETY: AppKit appearance name constants are valid on macOS.
        let themes = unsafe {
            [
                (NSAppearanceNameAqua, false),
                (NSAppearanceNameDarkAqua, true),
            ]
        };
        for (name, dark) in themes {
            window.setAppearance(Some(
                &NSAppearance::appearanceNamed(name).expect("appearance"),
            ));
            crate::common::settle(&window);
            let drawn = DrawnValues::DEFAULT.with_accent_in_force();
            let palette = if dark {
                drawn.dark.preview
            } else {
                drawn.light.preview
            };
            let mut colors = Vec::new();
            for diagram in [
                Diagram::Focus,
                Diagram::Warp,
                Diagram::Swap,
                Diagram::Resize,
            ] {
                let image = Artwork::Diagram(diagram)
                    .frame(dark, Some(&palette), None, Playback::Still)
                    .expect("approved artwork")
                    .raster(72, 48)
                    .expect("artwork pixels");
                for pixel in image.rgba.as_chunks::<4>().0 {
                    let min = *pixel[..3].iter().min().unwrap();
                    let max = *pixel[..3].iter().max().unwrap();
                    let color = PreviewColor(pixel[0], pixel[1], pixel[2]);
                    if pixel[3] == 255 && max - min > 40 && !colors.contains(&color) {
                        colors.push(color);
                    }
                }
            }
            assert!(!colors.is_empty(), "approved artwork has accent pixels");
            for picture in &pictures {
                assert!(
                    colors
                        .iter()
                        .any(|color| crate::common::shows(picture, *color)),
                    "diagram lacks a color from the approved artwork in dark={dark}"
                );
            }
        }
        window.close();
    }

    fn mouse_diagrams_animate_without_gestures(
        adapter: &AppKitRuntimeAdapter,
        mtm: MainThreadMarker,
    ) {
        tessera_ui_macos::set_reduce_motion_for_test(Some(false));
        adapter.once_after(Duration::ZERO, Box::new(|| {}));
        crate::common::spin();
        let window = crate::common::present_invisibly(adapter, mtm, SectionId::Mouse);
        let content = window.contentView().expect("window content");
        content.layoutSubtreeIfNeeded();
        crate::common::spin_for(0.1);
        let mut pictures = Vec::new();
        crate::common::pictures(&content, &mut pictures);
        // Nobody sees this window, and the player holds still under an occluded one.
        #[cfg(debug_assertions)]
        for view in &pictures {
            tessera_ui_macos::preferences::pictures::set_picture_visibility_for_native_test(
                view.downcast_ref().expect("a picture"),
                false,
                true,
            );
        }
        let snapshot = |view: &objc2_app_kit::NSView| {
            let bitmap = view
                .bitmapImageRepForCachingDisplayInRect(view.bounds())
                .unwrap();
            view.cacheDisplayInRect_toBitmapImageRep(view.bounds(), &bitmap);
            (0..bitmap.pixelsHigh())
                .flat_map(|y| (0..bitmap.pixelsWide()).map(move |x| (x, y)))
                .map(|(x, y)| {
                    let color = bitmap.colorAtX_y(x, y).unwrap();
                    [
                        color.redComponent(),
                        color.greenComponent(),
                        color.blueComponent(),
                        color.alphaComponent(),
                    ]
                    .map(|value| (value * 255.0).round() as u8)
                })
                .collect::<Vec<_>>()
        };
        let first: Vec<_> = pictures.iter().map(|view| snapshot(view)).collect();
        crate::common::spin_for(0.4);
        let second: Vec<_> = pictures.iter().map(|view| snapshot(view)).collect();
        assert!(
            first != second,
            "at least one approved diagram must animate without a gesture"
        );
        window.close();
        tessera_ui_macos::set_reduce_motion_for_test(None);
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
        assert!(crate::common::run_case(
            mtm,
            "diagrams_match_artwork",
            || {
                diagrams_match_artwork(&adapter, mtm);
            }
        ));
        assert!(crate::common::run_case(
            mtm,
            "mouse_diagrams_animate_without_gestures",
            || {
                mouse_diagrams_animate_without_gestures(&adapter, mtm);
            }
        ));
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
