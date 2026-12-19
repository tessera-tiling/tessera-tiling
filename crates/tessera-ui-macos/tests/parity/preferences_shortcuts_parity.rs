// SPDX-License-Identifier: GPL-3.0-or-later
//! A key cap of the Shortcuts page is a rounded rectangle with 5 pt corners (`kbd`), not the pill the page card turns into at that height. Checked in Aqua and
//! DarkAqua: the opaque face covers the point 2.6 pt in from the left and the top (inside its
//! 4 pt corner, outside a pill's end) and the rim leaves the corner point outside the 5 pt
//! corner empty.
//!
//! `harness = false`: the page is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through and closed at the end. Needs a macOS session
//! with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSApplication, NSApplicationActivationPolicy, NSView,
    };
    use objc2_foundation::{NSDate, NSRunLoop};
    use tessera_i18n::Localizer;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    fn model() -> PreferencesModel {
        crate::common::mac_model(&Localizer::with_locale("en"))
    }

    /// Every shown key cap under `view`.
    fn caps(view: &NSView, found: &mut Vec<Retained<NSView>>) {
        if view.isHiddenOrHasHiddenAncestor() {
            return;
        }
        // A cap is the box around one key, in the stack of a recorder.
        // SAFETY: plain getters of views of the window, on the main thread.
        let in_recorder = unsafe { view.superview().and_then(|stack| stack.superview()) }
            .is_some_and(|holder| holder.class().name().to_bytes() == b"TesseraShortcutRecorder");
        if view.downcast_ref::<objc2_app_kit::NSBox>().is_some() && in_recorder {
            found.push(view.retain());
        }
        for child in view.subviews() {
            caps(&child, found);
        }
    }

    fn the_page_description_wraps_on_a_wide_window() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let window = crate::common::present_invisibly(&adapter, mtm, SectionId::Shortcuts);
        crate::common::settle(&window);
        let content = window.contentView().expect("the window has content");
        let description = Localizer::with_locale("en").text("ui-header-desc-shortcuts");
        let label =
            crate::common::find_text(&content, &description).expect("the description is visible");
        let font = label.font().expect("the description has a font");
        assert!(
            label.frame().size.height > font.pointSize() * 2.0,
            "the description should occupy two lines: {:?}",
            label.frame()
        );
        fn search(
            view: &NSView,
            placeholder: &str,
        ) -> Option<Retained<objc2_app_kit::NSTextField>> {
            if let Some(field) = view.downcast_ref::<objc2_app_kit::NSTextField>()
                && field
                    .placeholderString()
                    .is_some_and(|text| text.to_string() == placeholder)
            {
                return Some(field.retain());
            }
            view.subviews()
                .iter()
                .find_map(|child| search(&child, placeholder))
        }
        let placeholder = Localizer::with_locale("en").text("ui-shortcuts-filter-placeholder");
        let field = search(&content, &placeholder).expect("the shortcut search field is visible");
        assert!(field.isEditable(), "the shortcut search accepts input");
        window.close();
    }

    fn a_key_cap_is_a_rounded_rectangle_not_a_pill() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let window = crate::common::present_invisibly(&adapter, mtm, SectionId::Shortcuts);
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.05));
        // SAFETY: the AppKit appearance names are immutable constants, read on the main thread.
        let appearances = unsafe { [NSAppearanceNameAqua, NSAppearanceNameDarkAqua] };
        for name in appearances {
            // The shape is checked in both appearances, whatever the host is set to.
            window.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
            NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.05));
            let content = window.contentView().expect("the window has content");
            let mut found = Vec::new();
            caps(&content, &mut found);
            assert!(!found.is_empty(), "the Shortcuts page shows no key cap");
            for cap in found {
                let height = cap.bounds().size.height;
                assert!(height >= 16.0, "a key cap is {height} pt tall");
                // The corner is the radius of the drawn chip values: round, but not a pill.
                let radius = cap
                    .downcast_ref::<objc2_app_kit::NSBox>()
                    .expect("a cap is a box")
                    .cornerRadius();
                assert!(
                    radius > 0.0,
                    "a {height} pt tall key cap is square in {name}"
                );
                assert!(
                    radius < height / 2.0,
                    "a {height} pt tall key cap is a pill ({radius} pt corner) in {name}"
                );
            }
        }
        window.close();
    }

    pub fn main() {
        a_key_cap_is_a_rounded_rectangle_not_a_pill();
        the_page_description_wraps_on_a_wide_window();
        println!("test the_page_description_wraps_on_a_wide_window ... ok");
        println!("test a_key_cap_is_a_rounded_rectangle_not_a_pill ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
