// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences sidebar is a source list: it shows the keyboard focus through its selected
//! row, as peer source lists do, and draws no ring around the whole list. The table keeps the
//! focus, its accessibility role and label; a focused button still carries the ring.
//!
//! `harness = false`: the views only exist on the process main thread. The window is made
//! transparent and click-through before the run loop can draw it and closed at the end.
//! Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{first_of, spin, walk};
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSButton, NSTableView,
        NSView, NSWindow,
    };
    use objc2_quartz_core::CALayer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange};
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

    fn has_ring(layer: &CALayer) -> bool {
        layer.name().is_some_and(|name| name.to_string() == RING_LAYER)
            // SAFETY: the runner owns the main thread and the layer outlives the read.
            || unsafe { layer.sublayers() }
                .is_some_and(|subs| subs.iter().any(|sub| has_ring(&sub)))
    }

    /// Whether a ring layer sits anywhere in the window's view tree.
    fn ring_in(window: &NSWindow) -> bool {
        let mut found = false;
        // SAFETY: the frame view is read on the main thread the runner owns.
        let root = unsafe {
            window
                .contentView()
                .expect("the window has content")
                .superview()
        }
        .unwrap_or_else(|| window.contentView().expect("the window has content"));
        walk(&root, &mut |view: &NSView| {
            found |= view.layer().is_some_and(|layer| has_ring(&layer));
        });
        found
    }

    fn first_button(view: &NSView) -> Option<Retained<NSButton>> {
        if view.isHidden() {
            return None;
        }
        if let Some(button) = view.downcast_ref::<NSButton>()
            && button.acceptsFirstResponder()
        {
            return Some(button.retain());
        }
        view.subviews()
            .iter()
            .find_map(|child| first_button(&child))
    }

    fn the_focused_sidebar_draws_no_ring(adapter: &AppKitRuntimeAdapter) {
        let window = open(adapter);
        let content = window.contentView().expect("the window has content");
        let table = first_of::<NSTableView>(&content).expect("the sidebar is a table");
        let role = table.accessibilityRole();
        let label = table.accessibilityLabel();
        assert!(window.makeFirstResponder(None), "the focus leaves");
        assert!(
            window.makeFirstResponder(Some(&table)),
            "the sidebar takes the focus"
        );
        for _ in 0..4 {
            spin();
        }
        assert!(
            window
                .firstResponder()
                .is_some_and(|responder| Retained::as_ptr(&responder).cast::<u8>()
                    == Retained::as_ptr(&table).cast::<u8>()),
            "the sidebar keeps the focus"
        );
        assert!(!ring_in(&window), "a focus ring is drawn on the sidebar");
        assert_eq!(table.accessibilityRole(), role, "the sidebar role changed");
        assert!(
            table
                .accessibilityLabel()
                .is_some_and(|now| !now.to_string().is_empty())
                && table.accessibilityLabel() == label,
            "the sidebar label changed or is empty: {label:?}"
        );

        let button = first_button(&content).expect("About has a button");
        assert!(
            window.makeFirstResponder(Some(&button)),
            "the button takes the focus"
        );
        for _ in 0..4 {
            spin();
        }
        assert!(ring_in(&window), "the focused button lost its ring");
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            crate::common::mac_model(&tessera_i18n::Localizer::with_locale("en")),
            Rc::new(|| crate::common::mac_model(&tessera_i18n::Localizer::with_locale("en"))),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        the_focused_sidebar_draws_no_ring(&adapter);
        println!("test the_focused_sidebar_draws_no_ring ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
