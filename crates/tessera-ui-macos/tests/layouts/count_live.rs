// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSButton, NSEvent, NSEventModifierFlags, NSEventType,
    NSTextField, NSTextView, NSWindow,
};
use objc2_foundation::{NSPoint, NSRange, NSString};
use tessera_app_test_support::count_live::{CountPage, End, count_moves_the_windows};
use tessera_app_test_support::undo_live::{Desk, mac_windows};
use tessera_backend_test_support::live_session::{exit_unrun, needs_disposable_desktop};
use tessera_i18n::Localizer;

use crate::common;
use crate::layouts_detail_click::{click, press_return_now};

struct AppKitCount {
    main: MainThreadMarker,
    name: String,
}

impl AppKitCount {
    fn window(&self) -> Option<Retained<NSWindow>> {
        NSApplication::sharedApplication(self.main).keyWindow()
    }

    fn field(&self, window: &NSWindow) -> Option<Retained<NSTextField>> {
        common::find(&*window.contentView()?, &|view| {
            view.downcast_ref::<NSTextField>().is_some_and(|field| {
                field.isEditable()
                    && field
                        .accessibilityLabel()
                        .is_some_and(|label| label.to_string() == self.name)
            })
        })?
        .downcast()
        .ok()
    }
}

impl CountPage for AppKitCount {
    fn shown_count(&self) -> Option<u32> {
        let window = self.window()?;
        self.field(&window)?.stringValue().to_string().parse().ok()
    }

    fn press(&mut self, more: bool, _: Option<(i32, i32)>) -> bool {
        let sign = if more { "+" } else { "\u{2212}" };
        let Some(window) = self.window() else {
            return false;
        };
        let Some(content) = window.contentView() else {
            return false;
        };
        let Some(button) = common::find(&content, &|view| {
            view.downcast_ref::<NSButton>().is_some_and(|button| {
                button.isEnabled()
                    && button.title().to_string() == sign
                    && button
                        .accessibilityHelp()
                        .is_some_and(|help| help.to_string() == self.name)
            })
        }) else {
            return false;
        };
        button.scrollRectToVisible(button.bounds());
        click(&window, &button, 0.5, 0.5);
        true
    }

    fn has_box(&self) -> bool {
        true
    }

    fn type_in(&mut self, count: u32, end: End, _: Option<(i32, i32)>) -> bool {
        let Some(window) = self.window() else {
            return false;
        };
        let Some(field) = self.field(&window) else {
            return false;
        };
        field.scrollRectToVisible(field.bounds());
        if field.currentEditor().is_none() {
            click(&window, &field, 0.5, 0.5);
        }
        let Some(editor) = field
            .currentEditor()
            .and_then(|editor| editor.downcast::<NSTextView>().ok())
        else {
            return false;
        };
        editor.setSelectedRange(NSRange::new(0, editor.string().length()));
        let digit = NSString::from_str(&count.to_string());
        // The shared table types 2 and 3, the adjacent keys on the ANSI number row.
        let Some(key) = (match count {
            2 => Some(19),
            3 => Some(20),
            _ => None,
        }) else {
            return false;
        };
        let Some(event) = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown, NSPoint::ZERO, NSEventModifierFlags::empty(), 0.0,
            window.windowNumber(), None, &digit, &digit, false, key,
        ) else {
            return false;
        };
        window.sendEvent(&event);
        match end {
            End::Return => press_return_now(&window),
            End::Leave => return window.makeFirstResponder(None),
            End::Open => {}
        }
        true
    }
}

pub fn run() {
    const CASE: &str = "macos_count_moves_the_windows";
    needs_disposable_desktop(CASE);
    if !tessera_ui_platform_macos::permission::accessibility_trusted() {
        exit_unrun(
            CASE,
            "Accessibility",
            "the native test process is not trusted",
        );
    }
    let (_own, frames) = mac_windows().expect("two windows of the test");
    let desk = Desk::live().expect("the macOS session");
    tessera_ui_platform_macos::runloop::set_activation_tap(None);
    let main = MainThreadMarker::new().expect("the process main thread");
    let page = AppKitCount {
        main,
        name: Localizer::with_locale("en").text("ui-label-main-pane-count"),
    };
    let result = count_moves_the_windows(
        "macOS (AppKit)",
        Rc::new(tessera_ui_macos::AppKitRuntimeAdapter::new()),
        &desk,
        page,
        frames,
    );
    assert_eq!(result, Ok(()));
}
