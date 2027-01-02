// SPDX-License-Identifier: GPL-3.0-or-later
//! A shortcut row's combination is one accessibility element: its label is the command name and
//! the combination the caps show, so VoiceOver reads "Cycle layout, ⌥⇧Space" and not a run of
//! separate glyph fields. The label carries the combination because VoiceOver reads a group's
//! label and not its value.
//!
//! `harness = false`: the page is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through and closed at the end. Needs a macOS session
//! with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
#[path = "recorder_draws_node.rs"]
mod recorder_draws_node;

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSStackView, NSTextField,
        NSView,
    };
    use objc2_foundation::{NSDate, NSRunLoop};
    use tessera_i18n::FluentArgs;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    fn model() -> PreferencesModel {
        crate::common::mac_model(&Localizer::with_locale("en"))
    }

    fn text_of(view: &NSView) -> Option<String> {
        view.downcast_ref::<NSTextField>()
            .map(|field| field.stringValue().to_string())
    }

    /// Every (name, caps stack) pair of a shown recorder under `view`: the name is the text its
    /// row shows, the caps the stack the recorder holds.
    fn rows(view: &NSView, found: &mut Vec<(String, Retained<NSStackView>)>) {
        if view.isHiddenOrHasHiddenAncestor() {
            return;
        }
        if view.class().name().to_bytes() == b"TesseraShortcutRecorder"
            && let Some(caps) = view
                .subviews()
                .iter()
                .find_map(|inner| inner.downcast::<NSStackView>().ok())
            // The row is the first view above the recorder that shows the name: the recorder
            // sits in the row's line of controls.
            && let Some(name) = std::iter::successors(
                // SAFETY: a plain getter of a view of the window, on the main thread.
                unsafe { view.superview() },
                // SAFETY: as above.
                |up| unsafe { up.superview() },
            )
            .find_map(|row| row.subviews().iter().find_map(|inner| text_of(&inner)))
        {
            found.push((name, caps));
        }
        for child in view.subviews() {
            rows(&child, found);
        }
    }

    /// The text of every cap of the stack, in order; the "+" drawn between two caps is no cap.
    fn caps_text(caps: &NSStackView) -> String {
        fn texts(view: &NSView, out: &mut String) {
            if let Some(text) = text_of(view) {
                out.push_str(&text);
            }
            for inner in view.subviews() {
                texts(&inner, out);
            }
        }
        let mut out = String::new();
        for cap in caps.arrangedSubviews() {
            if text_of(&cap).as_deref() == Some("+") {
                continue;
            }
            texts(&cap, &mut out);
        }
        out
    }

    fn the_caps_read_as_the_command_and_its_combination() {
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
        adapter.activate_action(&preferences_page_action(SectionId::Shortcuts));
        assert!(
            adapter.take_failures().is_empty(),
            "the window did not open"
        );
        let window = NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.05));
        let content = window.contentView().expect("the window has content");
        let mut found = Vec::new();
        rows(&content, &mut found);
        assert!(!found.is_empty(), "the Shortcuts page shows no row");
        for (name, caps) in found {
            // The control is the recorder, a button: VoiceOver reads its label (the command)
            // and its value (the combination).
            // SAFETY: a plain getter of a view of the window, on the main thread.
            let recorder = unsafe { caps.superview() }.expect("the caps sit in the recorder");
            assert!(
                recorder.isAccessibilityElement(),
                "{name}: the recorder is not an element"
            );
            let value = recorder
                .accessibilityValue()
                .and_then(|value| value.downcast::<objc2_foundation::NSString>().ok())
                .map(|value| value.to_string());
            assert_eq!(value, Some(caps_text(&caps)), "value of {name}");
            let label = caps.accessibilityLabel().map(|l| l.to_string());
            let combination = caps_text(&caps);
            let spoken = Localizer::with_locale("en").text_with(
                "ui-shortcut-row-spoken",
                &FluentArgs::from_iter([
                    ("action", name.as_str()),
                    ("combination", combination.as_str()),
                ]),
            );
            assert_eq!(label.as_deref(), Some(spoken.as_str()), "label of {name}");
        }
        window.close();
    }

    pub fn windowless() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        super::recorder_draws_node::recorder_draws_what_the_node_declares(mtm);
        println!("test recorder_draws_what_the_node_declares ... ok");
    }

    pub fn main() {
        windowless();
        the_caps_read_as_the_command_and_its_combination();
        println!("test the_caps_read_as_the_command_and_its_combination ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}

#[cfg(target_os = "macos")]
pub fn run_windowless() {
    native::windowless();
}
