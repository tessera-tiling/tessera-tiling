// SPDX-License-Identifier: GPL-3.0-or-later
//! A chip that is off (the ratio presets of the Layouts page) fills its layer with the inset
//! colour of the appearance the window is in: light in the light theme, dark in the dark one,
//! also after the theme changes while the page is open. Its ends are round, as a pill's.
//!
//! `harness = false`: the page is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it, and closed at
//! the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::settle;
    use crate::new_pages::*;

    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSButton, NSColor, NSColorSpace, NSControlStateValueOff, NSView,
    };
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::toolkit::names::Color;

    /// The sRGB bytes of the layer fill of `view`.
    fn fill_of(view: &NSView) -> Option<[i32; 3]> {
        let fill = view.layer()?.backgroundColor()?;
        let color = NSColor::colorWithCGColor(&fill)?;
        let srgb = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
        #[allow(clippy::cast_possible_truncation)]
        let channel = |value: f64| (value * 255.0).round() as i32;
        Some([
            channel(srgb.redComponent()),
            channel(srgb.greenComponent()),
            channel(srgb.blueComponent()),
        ])
    }

    fn the_off_chips_follow_the_window_appearance(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Layouts);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let mut chips = Vec::new();
        find_all(
            &content,
            &|view: &NSView| {
                view.class().name().to_string_lossy() == "TesseraChipButton"
                    && view
                        .downcast_ref::<NSButton>()
                        .is_some_and(|button| button.state() == NSControlStateValueOff)
            },
            &mut chips,
        );
        assert!(
            !chips.is_empty(),
            "the Layouts page shows chips that are off"
        );
        // `.chip-btn`: a preset is a pill, its ends as round as its height allows.
        for chip in &chips {
            let half = chip.frame().size.height / 2.0;
            let radius = chip.layer().map(|layer| layer.cornerRadius());
            assert!(half > 0.0, "the chip is laid out");
            assert_eq!(radius, Some(half), "the ends of a preset are round");
        }
        // Dark first, then light, then dark again: each switch happens with the page open.
        // SAFETY: the appearance name statics are valid on macOS.
        let themes = unsafe {
            [
                (NSAppearanceNameDarkAqua, true),
                (NSAppearanceNameAqua, false),
                (NSAppearanceNameDarkAqua, true),
            ]
        };
        let mut problems = Vec::new();
        for (name, dark) in themes {
            let appearance = NSAppearance::appearanceNamed(name).expect("system appearance");
            window.setAppearance(Some(&appearance));
            settle(&window);
            let wanted = Color::Inset.srgb(dark).map(i32::from);
            for chip in &chips {
                let found = fill_of(chip);
                let near = found
                    .is_some_and(|found| found.iter().zip(wanted).all(|(f, w)| (f - w).abs() <= 3));
                if !near {
                    problems.push(format!(
                        "dark {dark}: an off chip is filled {found:?}, not the inset {wanted:?}"
                    ));
                }
            }
        }
        window.close();
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    pub fn main() {
        let cases: [Case; 1] = [(
            "chip_fill_appearance_off_chips_follow_the_window",
            the_off_chips_follow_the_window_appearance,
        )];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
