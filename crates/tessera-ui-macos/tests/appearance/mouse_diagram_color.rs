// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of the Mouse page are drawn in the scheme accent of the theme (the accent in
//! force the core paints from the system accent the window reported), not in the text color: the stroke of the left window frame of every diagram, read back from a bitmap of the
//! view, has that color in both themes. The target zone of a diagram is tinted with that accent
//! and the pointer of the focus diagram is filled with it.
//!
//! `harness = false`: the page is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it, and closed at
//! the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::run_case;
    use crate::common::settle;
    use crate::common::spin;
    use std::rc::Rc;
    use std::time::Duration;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSApplication, NSApplicationActivationPolicy, NSColor, NSImageView, NSTableView, NSView,
        NSWindow,
    };
    use objc2_foundation::NSSize;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::diagram::DiagramFit;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::layout::WindowSpec;
    use tessera_ui::{PreferencesHost, Timers};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// Slack for the color conversion of the bitmap, in 0..=255 steps.
    const TOLERANCE: i32 = 3;

    fn model() -> PreferencesModel {
        crate::common::mac_model(&Localizer::with_locale("en"))
    }

    /// The preferences window open on the Mouse page in English, invisible.
    fn present(adapter: &AppKitRuntimeAdapter, mtm: MainThreadMarker) -> Retained<NSWindow> {
        adapter.once_after(Duration::ZERO, Box::new(|| {}));
        spin();
        let window = crate::common::present_invisibly(adapter, mtm, SectionId::Mouse);
        let minimum = window.contentMinSize();
        window.setContentSize(NSSize::new(
            minimum.width,
            f64::from(WindowSpec::PREFERENCES.height()).max(minimum.height),
        ));
        settle(&window);
        window
    }

    /// The pictures of the page: the image views of its diagram nodes (the sidebar's symbols
    /// are image views of a table, left out).
    fn find_all(view: &NSView, found: &mut Vec<Retained<NSView>>) {
        if view.isHidden() || view.downcast_ref::<NSTableView>().is_some() {
            return;
        }
        if view
            .downcast_ref::<NSImageView>()
            .is_some_and(|image| image.image().is_some())
        {
            found.push(view.retain());
        }
        for child in view.subviews() {
            find_all(&child, found);
        }
    }

    /// 0..=255 channels of `color`, which is in the color space of the bitmap it came from (a
    /// channel outside that gamut clamps).
    fn channels(color: &NSColor) -> [i32; 3] {
        #[allow(clippy::cast_possible_truncation)]
        [
            color.redComponent(),
            color.greenComponent(),
            color.blueComponent(),
        ]
        .map(|channel| (channel * 255.0).round().clamp(0.0, 255.0) as i32)
    }

    /// The pixels of the row `y` (points from the top of `view`), left to right, and the sRGB
    /// color `wanted`, both as channels in the color space of the bitmap.
    fn row_and_wanted(view: &NSView, y: f64, wanted: [u8; 3]) -> (Vec<[i32; 3]>, [i32; 3]) {
        let bounds = view.bounds();
        let bitmap = view
            .bitmapImageRepForCachingDisplayInRect(bounds)
            .expect("a bitmap for the view");
        view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
        #[allow(clippy::cast_precision_loss)]
        let scale = bitmap.pixelsWide() as f64 / bounds.size.width;
        #[allow(clippy::cast_possible_truncation)]
        let line = (y * scale) as isize;
        let row = (0..bitmap.pixelsWide())
            .map(|x| channels(&bitmap.colorAtX_y(x, line).expect("a pixel of the bitmap")))
            .collect();
        let [r, g, b] = wanted.map(|channel| f64::from(channel) / 255.0);
        let wanted = NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0)
            .colorUsingColorSpace(&bitmap.colorSpace())
            .expect("the accent in the bitmap's color space");
        (row, channels(&wanted))
    }

    /// The pixels of `view` under the grid points `points` (channels and alpha, 0..=255, in the
    /// color space of the bitmap), and the sRGB color `wanted` in that space.
    fn samples(
        view: &NSView,
        points: &[(i16, i16)],
        wanted: [u8; 3],
    ) -> (Vec<([i32; 3], i32)>, [i32; 3]) {
        let bounds = view.bounds();
        let fit = DiagramFit::of(bounds.size.width, bounds.size.height);
        let bitmap = view
            .bitmapImageRepForCachingDisplayInRect(bounds)
            .expect("a bitmap for the view");
        view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
        #[allow(clippy::cast_precision_loss)]
        let scale = bitmap.pixelsWide() as f64 / bounds.size.width;
        #[allow(clippy::cast_possible_truncation)]
        let pixels = points
            .iter()
            .map(|&(x, y)| {
                let (x, y) = fit.point(x, y);
                let color = bitmap
                    .colorAtX_y((x * scale) as isize, (y * scale) as isize)
                    .expect("a pixel of the bitmap");
                (
                    channels(&color),
                    (color.alphaComponent() * 255.0).round() as i32,
                )
            })
            .collect();
        let [r, g, b] = wanted.map(|channel| f64::from(channel) / 255.0);
        let wanted = NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0)
            .colorUsingColorSpace(&bitmap.colorSpace())
            .expect("the accent in the bitmap's color space");
        (pixels, channels(&wanted))
    }

    fn near(found: [i32; 3], wanted: [i32; 3]) -> bool {
        found
            .iter()
            .zip(wanted)
            .all(|(found, wanted)| (found - wanted).abs() <= TOLERANCE)
    }

    /// The focus diagram (second picture): its target zone is tinted with 14% of the accent over
    /// the page, and its pointer is solid accent.
    fn the_target_zone_is_tinted_and_the_pointer_is_filled_in_both_themes(
        adapter: &AppKitRuntimeAdapter,
        mtm: MainThreadMarker,
    ) {
        let window = present(adapter, mtm);
        let content = window.contentView().expect("the window has content");
        let mut diagrams = Vec::new();
        find_all(&content, &mut diagrams);
        let focus = &diagrams[1];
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
            let accented = DrawnValues::DEFAULT.with_accent_in_force();
            let scheme = if dark {
                &accented.dark
            } else {
                &accented.light
            };
            let tessera_ui::preview::PreviewColor(r, g, b) = scheme.preview.accent.fill;
            // (36, 24): the gap between the frames; (64, 38): the target zone, clear of the
            // pointer and of the frame stroke; (53, 26): inside the pointer.
            let (pixels, accent) = samples(focus, &[(36, 24), (64, 38), (53, 26)], [r, g, b]);
            let [(_, page), (zone, zone_alpha), (pointer, pointer_alpha)] =
                [pixels[0], pixels[1], pixels[2]];
            // The picture has no backdrop: the tint is the accent at 14% alpha (0.14 * 255 = 36),
            // and the pointer is opaque. The slack of the tint's color is wide: 8-bit premultiplied
            // channels at that alpha quantize coarsely.
            assert_eq!(page, 0, "the gap between the frames is bare");
            assert!(
                (33..=39).contains(&zone_alpha)
                    && zone.iter().zip(accent).all(|(z, t)| (z - t).abs() <= 16),
                "target zone {zone:?}/{zone_alpha} is not the accent {accent:?} at 14%"
            );
            assert!(
                pointer_alpha == 255 && near(pointer, accent),
                "pointer {pointer:?}/{pointer_alpha} is not the solid accent {accent:?}"
            );
        }
        window.close();
    }

    fn the_diagrams_are_stroked_in_the_scheme_accent_in_both_themes(
        adapter: &AppKitRuntimeAdapter,
        mtm: MainThreadMarker,
    ) {
        let window = present(adapter, mtm);
        let content = window.contentView().expect("the window has content");
        let mut diagrams = Vec::new();
        find_all(&content, &mut diagrams);
        assert_eq!(diagrams.len(), 4, "the Mouse page shows four diagrams");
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
            for diagram in &diagrams {
                // The frame's left edge is a stroke at the left of the picture; y = 24 is clear of
                // the arrows. Some pixel of the row, at its center, is the accent.
                let accented = DrawnValues::DEFAULT.with_accent_in_force();
                let scheme = if dark {
                    &accented.dark
                } else {
                    &accented.light
                };
                let tessera_ui::preview::PreviewColor(r, g, b) = scheme.preview.accent.stroke;
                let (row, wanted) = row_and_wanted(diagram, 24.0, [r, g, b]);
                assert!(
                    row.iter().any(|found| found
                        .iter()
                        .zip(wanted)
                        .all(|(found, wanted)| (found - wanted).abs() <= TOLERANCE)),
                    "no pixel of the row is the scheme accent {wanted:02x?}"
                );
            }
        }
        window.close();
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
        let stroked = "the_diagrams_are_stroked_in_the_scheme_accent_in_both_themes";
        let filled = "the_target_zone_is_tinted_and_the_pointer_is_filled_in_both_themes";
        let ok_stroked = run_case(mtm, stroked, || {
            the_diagrams_are_stroked_in_the_scheme_accent_in_both_themes(&adapter, mtm);
        });
        let ok_filled = run_case(mtm, filled, || {
            the_target_zone_is_tinted_and_the_pointer_is_filled_in_both_themes(&adapter, mtm);
        });
        assert!(
            ok_stroked && ok_filled,
            "failed tests: [{stroked:?}, {filled:?}]"
        );
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
