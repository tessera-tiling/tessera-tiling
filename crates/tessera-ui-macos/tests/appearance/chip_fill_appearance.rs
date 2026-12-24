// SPDX-License-Identifier: GPL-3.0-or-later
//! A chip that is off (a monitor of the map on the Areas page that is not the chosen one) fills
//! its layer with the inset colour of the appearance the window is in: light in the light theme,
//! dark in the dark one, also after the theme changes while the page is open.
//!
//! `harness = false`: the page is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it, and closed at
//! the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;

    use crate::common::{settle, window_over};
    use crate::new_pages::find_all;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSButton, NSColor, NSColorSpace, NSControlStateValueOff, NSView,
    };
    use tessera_i18n::Localizer;
    use tessera_ui::Design;
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::toolkit::drawn::DrawnValues;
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

    fn the_off_chips_follow_the_window_appearance() {
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
        model.monitors = vec![(1, "Left".to_owned()), (2, "Right".to_owned())];
        model.monitor_move_targets = model.monitors.clone();
        model.monitor_sizes = [(1, (2560, 1440)), (2, (1080, 1920))].into();
        model.focused_output = Some(1);
        model.drawn = DrawnValues::for_design(Design::MacOs);
        let (_adapter, window) = window_over(
            Rc::new(move || model.clone()),
            Rc::new(|_| Ok(())),
            SectionId::Session,
            mtm,
        );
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
            "the map shows a monitor that is not the chosen one"
        );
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
        the_off_chips_follow_the_window_appearance();
        println!("test chip_fill_appearance_off_chips_follow_the_window ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
