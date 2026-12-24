// SPDX-License-Identifier: GPL-3.0-or-later
//! The pointer and the keyboard as events a test sends to its own window, which finds the view
//! they are for. No event reaches the desktop of the logged-in person.

use objc2::rc::Retained;
use objc2::{DowncastTarget, MainThreadMarker, Message};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType,
    NSTextField, NSView, NSWindow,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSString};

use crate::common;

/// The shown control of type `T` that VoiceOver calls `label`.
pub fn named<T: Message + DowncastTarget>(window: &NSWindow, label: &str) -> Option<Retained<T>> {
    let content = window.contentView()?;
    common::find(&content, &|view| {
        view.downcast_ref::<T>().is_some()
            && view
                .accessibilityLabel()
                .is_some_and(|name| name.to_string() == label)
    })
    .and_then(|view| view.downcast::<T>().ok())
}

/// Presses and releases the pointer at `across` and `up`, shares of the size of `view`. The
/// window finds the view under the pointer, as it does for the reader's own click.
pub fn click(window: &NSWindow, view: &NSView, across: f64, up: f64) {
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

/// Clicks into `field` and puts `text` in place of what it holds.
pub fn type_in(window: &NSWindow, field: &NSTextField, text: &str) {
    click(window, field, 0.5, 0.5);
    let editor = field.currentEditor().expect("the click opens the box");
    editor.setString(&NSString::from_str(text));
}

pub fn press_return(window: &NSWindow) {
    let key = NSString::from_str("\r");
    let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        NSEventType::KeyDown, NSPoint::ZERO, NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, &key, &key, false, 36,
    )
    .expect("a key event");
    window.sendEvent(&event);
    common::spin();
}
