// SPDX-License-Identifier: GPL-3.0-or-later
//! The numbers of the layout card under the real pointer and the real keyboard: a click on an
//! arrow or on the slider reaches that control and not the card around it, and a typed number
//! counts after Return and after the box loses the focus.

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;
    use tessera_app_test_support::control_walk::layout_card::LayoutCard;

    use objc2::rc::Retained;
    use objc2::{DowncastTarget, MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType,
        NSImageView, NSSlider, NSStepper, NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSString};
    use tessera_ui::Platform;
    use tessera_ui::preferences::edit::{ControlId, slider_error_message};
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui_test_support::assert_eq;

    use crate::common;

    /// The shown control of type `T` that VoiceOver calls `label`.
    fn named<T: Message + DowncastTarget>(window: &NSWindow, label: &str) -> Retained<T> {
        let content = window.contentView().expect("the window has content");
        common::find(&content, &|view| {
            view.downcast_ref::<T>().is_some()
                && view
                    .accessibilityLabel()
                    .is_some_and(|name| name.to_string() == label)
        })
        .and_then(|view| view.downcast::<T>().ok())
        .unwrap_or_else(|| panic!("no control named {label:?}"))
    }

    /// Presses and releases the pointer at `across` and `up`, shares of the size of `view`. The
    /// window finds the view under the pointer, as it does for the reader's own click.
    fn click(window: &NSWindow, view: &NSView, across: f64, up: f64) {
        let size = view.bounds().size;
        let height = if view.isFlipped() { 1.0 - up } else { up };
        let point = NSPoint::new(size.width * across, size.height * height);
        let location = view.convertPoint_toView(point, None);
        let event = |kind, pressure| {
            NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind, location, NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, 0, 1, pressure,
            )
            .expect("a mouse event")
        };
        let app = NSApplication::sharedApplication(MainThreadMarker::from(window));
        // A control that follows the pointer in a loop of its own takes the release from the
        // queue; for any other the window gets it after the press.
        app.postEvent_atStart(&event(NSEventType::LeftMouseUp, 0.0), true);
        window.sendEvent(&event(NSEventType::LeftMouseDown, 1.0));
        // SAFETY: the mode is a constant of Foundation.
        let mode = unsafe { NSDefaultRunLoopMode };
        if let Some(release) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::LeftMouseUp,
            Some(&NSDate::distantPast()),
            mode,
            true,
        ) {
            window.sendEvent(&release);
        }
        common::spin();
    }

    /// The sign before `words`, the reason in the row of a number, and the label that shows them.
    fn refusal(
        window: &NSWindow,
        words: &str,
    ) -> Option<(Retained<NSImageView>, Retained<NSTextField>)> {
        let content = window.contentView().expect("the window has content");
        let label = common::find(&content, &|view| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|label| label.stringValue().to_string() == words)
        })?;
        // SAFETY: the window holds the label and the line it stands in during the call.
        let line = unsafe { label.superview() }.expect("the line of the reason");
        let sign = line
            .subviews()
            .iter()
            .find_map(|part| part.downcast::<NSImageView>().ok())
            .expect("the sign of the reason");
        Some((sign, label.downcast().ok()?))
    }

    fn type_in(window: &NSWindow, label: &str, text: &str) {
        let field: Retained<NSTextField> = named(window, label);
        click(window, &field, 0.5, 0.5);
        let editor = field.currentEditor().expect("the click opens the box");
        editor.setString(&NSString::from_str(text));
    }

    fn press_return(window: &NSWindow) {
        let key = NSString::from_str("\r");
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown, NSPoint::ZERO, NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, &key, &key, false, 36,
        )
        .expect("a key event");
        window.sendEvent(&event);
        common::spin();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let held = LayoutCard::open(Platform::MacOs);
        let names = held.names();
        let (read, write) = (held.clone(), held.clone());
        let (_adapter, window) = common::window_over(
            Rc::new(move || {
                let mut model = read.model();
                let mac = common::mac_model(&tessera_i18n::Localizer::with_locale("en"));
                model.drawn = mac.drawn;
                model.general.terms.modifier_names = mac.general.terms.modifier_names;
                model
            }),
            Rc::new(move |change| {
                write.apply(&change);
                Ok(())
            }),
            SectionId::Layouts,
            mtm,
        );
        common::settle(&window);
        // The window is invisible: a click of the logged-in person on it would take the keyboard
        // from them.
        assert!(window.ignoresMouseEvents());

        let count = |what: &str, wanted: u32| {
            assert_eq!(held.model().main_pane_count, wanted, "{what}");
            let shown = named::<NSTextField>(&window, &names.count).stringValue();
            assert_eq!(shown.to_string(), wanted.to_string(), "{what}");
        };
        let arrow = |up: f64| {
            let arrows: Retained<NSStepper> = named(&window, &names.count);
            // On a loaded Mac the repeat of a held arrow can come before the release of the click.
            arrows.setAutorepeat(false);
            click(&window, &arrows, 0.5, up);
        };
        arrow(0.75);
        count("the upper arrow", 2);
        arrow(0.75);
        count("the upper arrow again", 3);
        arrow(0.25);
        count("the lower arrow", 2);

        type_in(&window, &names.count, "1");
        press_return(&window);
        count("typed, then Return", 1);
        type_in(&window, &names.count, "2");
        window.makeFirstResponder(None);
        common::spin();
        count("typed, then the box left", 2);
        type_in(&window, &names.count, "4");
        arrow(0.75);
        count("typed, then the upper arrow", 5);
        type_in(&window, &names.count, "3");
        arrow(0.25);
        count("typed, then the lower arrow", 2);
        type_in(&window, &names.count, "3");
        arrow(0.25);
        count("typed, then back to the number in use", 2);
        type_in(&window, &names.count, "x");
        arrow(0.75);
        assert_eq!(
            held.model().main_pane_count,
            2,
            "a text is not stepped from"
        );
        let reason = tessera_i18n::Localizer::with_locale("en")
            .text(slider_error_message(ControlId::MainPaneCount.id()).as_str());
        let (sign, words) = refusal(&window, &reason).expect("the reason stands in the row");
        assert!(sign.image().is_some(), "the sign is drawn");
        let (sign, words) = (sign.frame(), words.frame());
        assert!(
            sign.size.width > 0.0 && sign.origin.x + sign.size.width <= words.origin.x,
            "the sign stands before the first word: {sign:?}, {words:?}"
        );
        type_in(&window, &names.count, "2");
        press_return(&window);
        assert!(
            refusal(&window, &reason).is_none(),
            "a taken number takes the reason away"
        );

        let slider: Retained<NSSlider> = named(&window, &names.size);
        let before = held.model().main_pane_ratio_percent;
        click(&window, &slider, 0.9, 0.5);
        assert!(
            held.model().main_pane_ratio_percent > before,
            "the slider stays at {before}"
        );
        window.close();
    }
}

#[cfg(target_os = "macos")]
pub use native::main as run;
