// SPDX-License-Identifier: GPL-3.0-or-later
//! Pro ends on a Pro page while a window of another application stands in front: the row of
//! Activate takes the focus of the Preferences window, which stays where it is.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSEventMask, NSWindow};
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString};
use objc2_core_graphics::{
    CGWindowID, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowOwnerPID,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode};
use tessera_backend_test_support::live_session::{needs_disposable_desktop, unrun};
use tessera_backend_test_support::own_windows::{
    OwnWindows, focus_witness_ready, mac_front_pid, prepare_focus_witness,
};
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui_macos::MacHarness;
use tessera_ui_test_support::conformance::{
    BackgroundProjection, assert_pro_withdrawal_in_background,
};
use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};

use crate::common;

const NAME: &str = "pro_withdrawal_in_background";

/// Handles the events of the program, as its own loop does, until `done` or the time is over.
/// AppKit learns that the program came forward, or went back, from an event.
fn events_until(app: &NSApplication, time: Duration, done: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + time;
    while !done() {
        if Instant::now() >= deadline {
            return false;
        }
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
    true
}

/// The process of each window that the window server stacks in front of `window`.
fn in_front_of(window: &NSWindow) -> Vec<u32> {
    let number = CGWindowID::try_from(window.windowNumber()).expect("a window on the screen");
    let list = CGWindowListOption::OptionOnScreenAboveWindow;
    let above = CGWindowListCopyWindowInfo(list, number).expect("the window server answers");
    // SAFETY: the list holds a dictionary for each window, and its keys are strings. Only the
    // process is read, whose value is a number.
    let above =
        unsafe { CFRetained::cast_unchecked::<CFArray<CFDictionary<CFString, CFNumber>>>(above) };
    above
        .iter()
        .filter_map(|info| {
            // SAFETY: the key is a constant of CoreGraphics.
            let owner = info.get(unsafe { kCGWindowOwnerPID })?.as_i32()?;
            u32::try_from(owner).ok()
        })
        .collect()
}

pub fn run() {
    needs_disposable_desktop(NAME);
    let mtm = MainThreadMarker::new().expect("the main thread");
    let app = NSApplication::sharedApplication(mtm);
    // An activation the window asks for must reach the desktop to be seen there.
    tessera_ui_platform_macos::runloop::set_activation_tap(None);
    let policy = NSApplicationActivationPolicy::Regular;
    assert!(app.setActivationPolicy(policy), "AppKit refused {policy:?}");
    tessera_ui_macos::set_shown_window_policy(policy);

    let words = tessera_i18n::Localizer::with_locale("en");
    let sections = register();
    let held = Rc::new(RefCell::new(common::mac_model(&words)));
    let pages = update(&mut held.borrow_mut(), true);
    let (activate, sync) = (pages[0].0, pages[1].0);
    let read = Rc::clone(&held);
    let harness = MacHarness::with_sections(
        Rc::new(move || read.borrow().clone()),
        Rc::new(|_| Ok(())),
        sections,
    );
    harness.post(WindowInput::Width(1200));
    harness.post(WindowInput::Open {
        page: Some("about".into()),
    });
    common::spin();
    harness.post(WindowInput::SectionPicked(sync));
    let window = harness.window().expect("an open window");
    window.makeKeyAndOrderFront(None);
    tessera_ui_platform_macos::runloop::activate();
    let long = Duration::from_secs(10);
    assert!(
        events_until(&app, long, || app.isActive() && window.isKeyWindow()),
        "Preferences never came forward: active {}, key {}",
        app.isActive(),
        window.isKeyWindow()
    );

    let mut others = OwnWindows::default();
    let other = others
        .focus_witness()
        .expect("the other application starts");
    let front = prepare_focus_witness(other)
        && events_until(&app, long, || focus_witness_ready(other) && !app.isActive());
    if !front {
        let state = others.mac_status(other);
        drop(others);
        unrun(NAME, "another application in front", &state);
        return;
    }

    assert_pro_withdrawal_in_background(
        activate,
        sync,
        || {
            let above = in_front_of(&window);
            println!("front {:?}, above Preferences {above:?}", mac_front_pid());
            BackgroundProjection {
                section: harness.section(),
                focused: harness.focused(),
                preferences_active: app.isActive() || window.isKeyWindow(),
                other_active: mac_front_pid() == Some(other) && above.contains(&other),
            }
        },
        || {
            update(&mut held.borrow_mut(), false);
            harness.post(WindowInput::ModelChanged);
            // Long enough for a window that comes forward to be there.
            events_until(&app, Duration::from_secs(1), || false);
        },
    );
    assert!(window.isVisible(), "the window stays open");
    window.close();
    common::spin();
}
