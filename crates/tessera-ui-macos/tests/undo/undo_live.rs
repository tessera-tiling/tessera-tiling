// SPDX-License-Identifier: GPL-3.0-or-later
//! Undo of a setting on the macOS desktop (`tessera_app_test_support::undo_live`). It presses the
//! controls of its own AppKit window directly. That window is transparent and never activates its
//! program: no mouse or key event reaches the desktop of the logged-in person.
//!
//! The session tiles fake windows, also when this process has the Accessibility trust of its
//! terminal: the real windows belong to that person. So the window and the file are proven, and the
//! places of real windows are `UNRUN`. Only with `TESSERA_DISPOSABLE_DESKTOP=1` does it tile two
//! real windows of an application that it starts.

use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message, sel};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSButton, NSEvent,
    NSEventModifierFlags, NSEventType, NSSlider, NSView, NSWindow,
};
use objc2_foundation::{NSObjectProtocol, NSPoint, NSString};
use tessera_app_test_support::undo_input::{Check, InputPage, check_input};
use tessera_app_test_support::undo_live::{
    Desk, GapPage, mac_windows, undo_moves_the_windows_back,
};
use tessera_i18n::Localizer;

fn find(view: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
    if view.isHidden() {
        return None;
    }
    if matches(view) {
        return Some(view.retain());
    }
    view.subviews()
        .iter()
        .find_map(|child| find(&child, matches))
}

/// The controls of the AppKit window.
struct AppKitPage {
    main: MainThreadMarker,
    gap: String,
    undo: String,
}

impl AppKitPage {
    fn shown(&self, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
        NSApplication::sharedApplication(self.main)
            .windows()
            .iter()
            .filter(|window: &Retained<NSWindow>| window.isVisible())
            .find_map(|window| {
                window.setAlphaValue(0.0);
                window.setIgnoresMouseEvents(true);
                find(&*window.contentView()?, matches)
            })
    }

    fn slider(&self) -> Option<Retained<NSSlider>> {
        self.shown(&|view| {
            view.downcast_ref::<NSSlider>().is_some()
                && view
                    .accessibilityLabel()
                    .is_some_and(|label| label.to_string().starts_with(&self.gap))
        })?
        .downcast()
        .ok()
    }

    fn undo(&self) -> Option<Retained<NSButton>> {
        self.shown(&|view| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == self.undo)
        })?
        .downcast()
        .ok()
    }
}

impl GapPage for AppKitPage {
    fn set_gap(&self, pixels: u32) -> bool {
        let Some(slider) = self.slider().filter(|slider| slider.isEnabled()) else {
            return false;
        };
        slider.setDoubleValue(f64::from(pixels));
        // SAFETY: the action and target are the ones the page wired to this control.
        unsafe { slider.sendAction_to(slider.action(), slider.target().as_deref()) }
    }

    fn shown_gap(&self) -> Option<u32> {
        self.slider()
            .map(|slider| slider.doubleValue().round() as u32)
    }

    fn offers_undo(&self) -> bool {
        self.undo().is_some()
    }

    fn focus_undo(&self) -> bool {
        self.undo().is_some_and(|button| {
            button
                .window()
                .is_some_and(|window| window.makeFirstResponder(Some(&button)))
        })
    }

    fn press_undo(&self) -> bool {
        self.undo()
            .map(|button| {
                // SAFETY: a button of the page, on the main thread; its action is the page's.
                unsafe { button.performClick(None) }
            })
            .is_some()
    }
}

impl InputPage for AppKitPage {
    type Pointer = ();

    /// The pointer belongs to the logged-in person.
    fn move_to_undo(&self, (): &mut (), _: Option<(i32, i32)>) -> bool {
        false
    }

    fn hovering_without_focus(&self) -> bool {
        false
    }

    /// Hands Command+Z to the main menu of this program, where AppKit sends it too.
    fn undo_key(&self) {
        let window = self
            .slider()
            .and_then(|slider| slider.window())
            .expect("the gap window");
        let menu = NSApplication::sharedApplication(self.main)
            .mainMenu()
            .expect("the main menu");
        let undo = menu
            .itemArray()
            .iter()
            .filter_map(|holder| holder.submenu())
            .flat_map(|submenu| submenu.itemArray())
            .find(|item| item.action() == Some(sel!(undo:)))
            .expect("the menu has Undo");
        // AppKit looks for the target from the first responder of the key window. This program is
        // not in front and has no key window, so the test walks that chain.
        let target = std::iter::successors(window.firstResponder(), |responder| {
            // SAFETY: reading the responder chain of a live window, on the main thread.
            unsafe { responder.nextResponder() }
        })
        .find(|responder| responder.respondsToSelector(sel!(undo:)));
        // SAFETY: the target outlives the press that follows at once.
        unsafe { undo.setTarget(target.as_deref().map(AsRef::as_ref)) };
        let z = NSString::from_str("z");
        let press = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            NSPoint::ZERO,
            NSEventModifierFlags::Command,
            0.0,
            window.windowNumber(),
            None,
            &z,
            &z,
            false,
            6,
        )
        .expect("the key event");
        assert!(menu.performKeyEquivalent(&press), "the menu takes the key");
    }
}

/// The program as a menu-bar agent, and the controls of the window it will open.
fn start() -> (Rc<tessera_ui_macos::AppKitRuntimeAdapter>, AppKitPage) {
    let words = Localizer::with_locale("en");
    let main = MainThreadMarker::new().expect("the process main thread");
    // A menu-bar agent takes no focus from the program in front.
    let agent = NSApplicationActivationPolicy::Accessory;
    NSApplication::sharedApplication(main).setActivationPolicy(agent);
    tessera_ui_macos::set_shown_window_policy(agent);
    // Hidden in the turn of the loop that opens it: the person never sees it.
    tessera_ui_macos::set_front_tap(Some(Rc::new(move |_| {
        for window in NSApplication::sharedApplication(main).windows() {
            window.setAlphaValue(0.0);
            window.setIgnoresMouseEvents(true);
        }
    })));
    let page = AppKitPage {
        main,
        gap: words.text("ui-label-window-margin-size"),
        undo: words.text("ui-toast-undo"),
    };
    let runtime = Rc::new(tessera_ui_macos::AppKitRuntimeAdapter::new());
    crate::common::grant(&runtime);
    (runtime, page)
}

/// Two changes of the gap, then Command+Z twice: both go back, the newest first.
pub fn two_undo_keys() {
    let (runtime, page) = start();
    let (desk, frames) = Desk::fake();
    assert_eq!(
        check_input(runtime, &desk, page, Check::Keys, frames),
        Ok(())
    );
}

pub fn run() {
    let (runtime, page) = start();
    if std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() == Ok("1") {
        let (own, frames) = mac_windows().expect("two windows of the test");
        let desk = Desk::live().expect("the macOS session");
        let result = undo_moves_the_windows_back(runtime, &desk, page, frames);
        drop(own);
        return assert_eq!(result, Ok(()));
    }
    tessera_app_test_support::test_env::skip(
        "macos_undo_moves_real_windows_back",
        "the desktop belongs to the logged-in person; fake windows stand in",
    );
    let (desk, frames) = Desk::fake();
    assert_eq!(
        undo_moves_the_windows_back(runtime, &desk, page, frames),
        Ok(())
    );
}
