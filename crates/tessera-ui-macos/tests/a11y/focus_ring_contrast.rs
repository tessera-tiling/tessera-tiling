// SPDX-License-Identifier: GPL-3.0-or-later
//! The keyboard focus ring of the Preferences window is the core's `Focus` colour, drawn once
//! by the window: WCAG 2.4.7 / 1.4.11 ask 3:1 against what it is drawn on, and AppKit's own
//! ring (the soft system indicator, 2.4:1 on white) does not give it. The focused control
//! keeps no system ring and carries a ring layer whose border meets 3:1 on the window in the
//! light and the dark appearance.
//!
//! `harness = false`: the views only exist on the process main thread. The window is made
//! transparent and click-through before the run loop can draw it and closed at the end.
//! Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::spin;
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSApplication, NSApplicationActivationPolicy, NSButton, NSColor, NSColorSpace,
        NSFocusRingType, NSView, NSWindow,
    };
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange};
    use tessera_ui::toolkit::names::Color;
    use tessera_ui::wcag::contrast_ratio;
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// The name of the ring layer the window puts on the focused control.
    const RING_LAYER: &str = "tessera-focus-ring";

    fn open(adapter: &AppKitRuntimeAdapter) -> Retained<NSWindow> {
        let app = NSApplication::sharedApplication(
            MainThreadMarker::new().expect("the test owns the main thread"),
        );
        adapter.activate_action(&preferences_page_action(SectionId::About));
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the window did not open: {failures:?}");
        let window = app
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        for _ in 0..6 {
            spin();
        }
        window
    }

    fn first_button(view: &NSView) -> Option<Retained<NSButton>> {
        if view.isHidden() {
            return None;
        }
        if let Some(button) = view.downcast_ref::<NSButton>()
            && button.acceptsFirstResponder()
            // SAFETY: `superview` is read on the main thread the runner owns.
            && unsafe { button.superview() }.is_some()
        {
            return Some(button.retain());
        }
        view.subviews()
            .iter()
            .find_map(|child| first_button(&child))
    }

    /// The sRGB channels (0..=255) of a layer's border colour.
    fn border_rgb(layer: &objc2_quartz_core::CALayer) -> [f64; 3] {
        let color = layer
            .borderColor()
            .expect("the ring layer has a border colour");
        let color = NSColor::colorWithCGColor(&color).expect("the border colour is an NSColor");
        let color = color
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("the border colour is in sRGB");
        [
            color.redComponent(),
            color.greenComponent(),
            color.blueComponent(),
        ]
        .map(|unit| unit * 255.0)
    }

    fn the_focused_control_carries_a_ring_of_3_to_1(adapter: &AppKitRuntimeAdapter) {
        let window = open(adapter);
        let button = first_button(&window.contentView().expect("the window has content"))
            .expect("About has a button");
        for (name, dark) in [("light", false), ("dark", true)] {
            window.setAppearance(
                // SAFETY: the extern statics are AppKit appearance names, valid for the process.
                NSAppearance::appearanceNamed(unsafe {
                    if dark {
                        NSAppearanceNameDarkAqua
                    } else {
                        NSAppearanceNameAqua
                    }
                })
                .as_deref(),
            );
            assert!(window.makeFirstResponder(None), "{name}: the focus leaves");
            assert!(
                window.makeFirstResponder(Some(&button)),
                "{name}: the button takes the focus"
            );
            for _ in 0..4 {
                spin();
            }
            assert_eq!(
                button.focusRingType(),
                NSFocusRingType::None,
                "{name}: AppKit still draws its own ring"
            );
            let ring = button
                .layer()
                .and_then(|layer| {
                    // SAFETY: the runner owns the main thread and the layer outlives the read.
                    unsafe { layer.sublayers() }.and_then(|subs| {
                        subs.iter()
                            .find(|sub| sub.name().is_some_and(|n| n.to_string() == RING_LAYER))
                    })
                })
                .unwrap_or_else(|| panic!("{name}: the focused control has no ring layer"));
            let (ring_size, control_size) = (ring.frame().size, button.bounds().size);
            assert!(
                ring_size.width > control_size.width && ring_size.height > control_size.height,
                "{name}: the ring {ring_size:?} does not surround the control {control_size:?}"
            );
            let surface = Color::WindowBackground.srgb(dark).map(f64::from);
            let ratio = contrast_ratio(border_rgb(&ring), surface);
            assert!(
                ratio >= 3.0,
                "{name}: the ring {:?} is {ratio:.2}:1 on the window {surface:?}, under 3:1",
                border_rgb(&ring)
            );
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
            crate::common::mac_model(&tessera_i18n::Localizer::with_locale("pt-BR")),
            Rc::new(|| crate::common::mac_model(&tessera_i18n::Localizer::with_locale("pt-BR"))),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        the_focused_control_carries_a_ring_of_3_to_1(&adapter);
        println!("test the_focused_control_carries_a_ring_of_3_to_1 ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
