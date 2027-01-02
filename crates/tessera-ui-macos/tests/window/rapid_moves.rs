// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::{Duration, Instant};
use std::{cell::RefCell, rc::Rc};

use objc2::{MainThreadMarker, msg_send, rc::Retained};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSButton, NSEvent, NSEventMask,
    NSEventModifierFlags, NSEventType, NSPopUpButton, NSView, NSWindow,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSString};
use tessera_i18n::Localizer;
use tessera_ui::{PreferencesChange, SectionId, preferences::layout_label};
use tessera_ui_test_support::conformance::rapid_moves::{
    self, HoldFirst, LAYOUTS, MoveInput, RULES,
};

fn label(view: &NSView) -> String {
    view.accessibilityLabel()
        .map(|text| text.to_string())
        .unwrap_or_default()
}

fn rows(view: &NSView, section: SectionId) -> Vec<Retained<NSView>> {
    let kind = b"TesseraTurningStack";
    let matching: Vec<_> = view
        .subviews()
        .iter()
        .filter(|row| {
            row.class().name().to_bytes() == kind
                && (section != SectionId::Rules
                    || crate::common::find(row, &|view| {
                        view.downcast_ref::<NSButton>().is_some()
                            && label(view).starts_with("Move the rule")
                    })
                    .is_some())
        })
        .collect();
    if matching.len() == 3 {
        return matching;
    }
    view.subviews()
        .iter()
        .map(|child| rows(&child, section))
        .find(|rows| !rows.is_empty())
        .unwrap_or_default()
}

fn key(window: &NSWindow, view: &NSView, layout: bool) {
    if layout {
        let characters = NSString::from_str("\u{f701}");
        let down = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown, Default::default(), NSEventModifierFlags::Option | NSEventModifierFlags::Function,
            0.0, window.windowNumber(), None, &characters, &characters, false, 125,
        ).unwrap();
        // SAFETY: the test owns the cycle row on the AppKit main thread.
        let _: () = unsafe { msg_send![view, keyDown: &*down] };
    } else {
        assert!(window.makeFirstResponder(Some(view)));
        let characters = NSString::from_str(" ");
        for (kind, modifiers, repeat) in [
            (NSEventType::KeyDown, NSEventModifierFlags::empty(), false),
            (NSEventType::KeyDown, NSEventModifierFlags::empty(), true),
            (NSEventType::KeyUp, NSEventModifierFlags::empty(), false),
            (NSEventType::KeyDown, NSEventModifierFlags::Shift, false),
            (NSEventType::KeyUp, NSEventModifierFlags::Shift, false),
            (NSEventType::KeyDown, NSEventModifierFlags::Control, false),
            (NSEventType::KeyUp, NSEventModifierFlags::Control, false),
            (NSEventType::KeyDown, NSEventModifierFlags::Option, false),
            (NSEventType::KeyUp, NSEventModifierFlags::Option, false),
            (NSEventType::KeyDown, NSEventModifierFlags::Command, false),
            (NSEventType::KeyUp, NSEventModifierFlags::Command, false),
        ] {
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind, Default::default(), modifiers,
                0.0, window.windowNumber(), None, &characters, &characters, repeat, 49,
            ).unwrap();
            if modifiers.is_empty() {
                window.sendEvent(&event);
            } else if kind == NSEventType::KeyDown {
                // SAFETY: the target is the focused view on the main thread.
                let _: () = unsafe { msg_send![view, keyDown: &*event] };
            }
        }
    }
}

pub fn run() {
    check(
        &[
            (SectionId::Rules, MoveInput::Button),
            (SectionId::Layouts, MoveInput::Key),
            (SectionId::Layouts, MoveInput::Button),
        ],
        false,
    );
    check(&[(SectionId::Rules, MoveInput::Button)], true);
}

pub fn rule_move_space_with_desktop_focus() {
    tessera_backend_test_support::live_session::needs_disposable_desktop(
        "rule_move_space_with_desktop_focus",
    );
    tessera_ui_platform_macos::runloop::set_activation_tap(None);
    let mtm = MainThreadMarker::new().expect("the main thread");
    let app = NSApplication::sharedApplication(mtm);
    let requested = NSApplicationActivationPolicy::Regular;
    assert!(
        app.setActivationPolicy(requested),
        "AppKit refused {requested:?}"
    );
    tessera_ui_macos::set_shown_window_policy(requested);
    check(&[(SectionId::Rules, MoveInput::Key)], false);
}

fn check(cases: &[(SectionId, MoveInput)], accessibility: bool) {
    let mtm = MainThreadMarker::new().unwrap();
    let localizer = Localizer::with_locale("en");
    let labels = LAYOUTS.map(|id| layout_label(id, &localizer));
    for &(section, input) in cases {
        let held = Rc::new(RefCell::new(rapid_moves::model()));
        let sent = Rc::new(RefCell::new(Vec::new()));
        let hold = Rc::new(HoldFirst::default());
        let read = Rc::clone(&held);
        let (answer, sink) = (Rc::clone(&hold), Rc::clone(&sent));
        let (_adapter, window) = crate::common::window_over(
            Rc::new(move || read.borrow().clone()),
            Rc::new(move |change: PreferencesChange| {
                answer.before_answer();
                rapid_moves::advance(&mut held.borrow_mut(), &change);
                sink.borrow_mut().push(change);
                Ok(())
            }),
            section,
            mtm,
        );
        if section == SectionId::Rules && matches!(input, MoveInput::Key) {
            let app = NSApplication::sharedApplication(mtm);
            window.setAlphaValue(1.0);
            window.makeKeyAndOrderFront(None);
            tessera_ui_platform_macos::runloop::activate();
            let deadline = Instant::now() + Duration::from_secs(2);
            while !(app.isActive() && window.isKeyWindow()) && Instant::now() < deadline {
                // SAFETY: AppKit owns the static run-loop mode name.
                let mode = unsafe { NSDefaultRunLoopMode };
                if let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
                    NSEventMask::Any,
                    Some(&NSDate::dateWithTimeIntervalSinceNow(0.05)),
                    mode,
                    true,
                ) {
                    app.sendEvent(&event);
                }
            }
            let state = (app.activationPolicy(), app.isActive(), window.isKeyWindow());
            println!(
                "Rules desktop focus: requested Regular; actual policy, active, key = {state:?}"
            );
            assert_eq!(state, (NSApplicationActivationPolicy::Regular, true, true));
        }
        crate::common::spin_pooled();
        let content = window.contentView().unwrap();
        let moves = rows(&content, section);
        assert_eq!(moves.len(), 3, "{section:?}: native rows");
        let control = match section {
            SectionId::Rules => crate::common::find(&content, &|view| {
                view.downcast_ref::<NSButton>().is_some()
                    && label(view).contains("later")
                    && label(view).to_lowercase().contains("alpha")
            })
            .expect("rule Move later"),
            SectionId::Layouts if matches!(input, MoveInput::Button) => {
                crate::common::find(&content, &|view| {
                    view.downcast_ref::<NSPopUpButton>().is_some()
                        && label(view).starts_with("Move ")
                })
                .expect("layout Move menu")
            }
            SectionId::Layouts => moves[0].clone(),
            _ => unreachable!(),
        };
        let owner = window.clone();
        hold.press_twice(move || match (section, input) {
            (_, MoveInput::Key) => key(&owner, &control, section == SectionId::Layouts),
            (SectionId::Rules, MoveInput::Button) => {
                if accessibility {
                    assert!(owner.makeFirstResponder(Some(&control)));
                    // SAFETY: the button belongs to the main-thread test window.
                    let _: bool = unsafe { msg_send![&*control, accessibilityPerformPress] };
                    return;
                }
                // SAFETY: the button belongs to the main-thread test window.
                unsafe {
                    control
                        .downcast_ref::<NSButton>()
                        .unwrap()
                        .performClick(None)
                }
            }
            (SectionId::Layouts, MoveInput::Button) => {
                let menu = control.downcast_ref::<NSPopUpButton>().unwrap();
                menu.selectItemAtIndex(1);
                // SAFETY: AppKit uses this action and target for the selected native menu item.
                assert!(unsafe { menu.sendAction_to(menu.action(), menu.target().as_deref()) });
            }
            _ => unreachable!(),
        });
        crate::common::spin_pooled();
        content.layoutSubtreeIfNeeded();
        let mut moved = rows(&content, section);
        let position = |view: &NSView| {
            let y = view
                .convertPoint_toView(view.bounds().mid(), Some(&content))
                .y;
            if content.isFlipped() { y } else { -y }
        };
        moved.sort_by(|left, right| position(left).total_cmp(&position(right)));
        let order = std::array::from_fn(|i| {
            let names = if section == SectionId::Rules {
                RULES.map(|id| id.rsplit('.').next().unwrap().to_owned())
            } else {
                labels.clone()
            };
            names
                .iter()
                .position(|name| {
                    crate::common::find(&moved[i], &|view| {
                        label(view).to_lowercase().contains(&name.to_lowercase())
                            || view
                                .downcast_ref::<objc2_app_kit::NSTextField>()
                                .is_some_and(|text| {
                                    text.stringValue()
                                        .to_string()
                                        .to_lowercase()
                                        .contains(&name.to_lowercase())
                                })
                    })
                    .is_some()
                })
                .expect("moved row has a native name")
        });
        let focus = window
            .firstResponder()
            .and_then(|view| view.downcast::<NSView>().ok());
        let focused = focus.is_some_and(|view| view == moved[2] || view.isDescendantOf(&moved[2]));
        rapid_moves::assert_native_move(section, input, &sent.borrow(), order, focused);
        window.close();
        crate::common::spin_pooled();
    }
}
