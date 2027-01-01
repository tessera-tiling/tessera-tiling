// SPDX-License-Identifier: GPL-3.0-or-later
//! The window host of the full-screen live case.
#![allow(unsafe_code)]

use std::path::Path;

use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSColor, NSEventMask,
    NSScreen, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize, NSString};

/// The host: one titled, fullscreen-capable window, until the stop file appears in `state` or the
/// driver is gone: a killed driver writes no stop file.
pub(super) fn run(state: &Path, title: &str) {
    let driver: libc::pid_t = std::env::var("TESSERA_FULLSCREEN_DRIVER")
        .ok()
        .and_then(|pid| pid.parse().ok())
        .expect("the driver of the host");
    // SAFETY: signal 0 sends nothing; it only asks whether the process exists.
    let driven = || unsafe { libc::kill(driver, 0) } == 0;
    if !driven() {
        return;
    }
    let mtm = MainThreadMarker::new().expect("runs on the main thread (harness = false)");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    app.finishLaunching();
    let screens = NSScreen::screens(mtm);
    let index: usize = std::env::var("TESSERA_FULLSCREEN_ON_DISPLAY")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let visible = screens
        .objectAtIndex(index.min(screens.count() - 1))
        .visibleFrame();
    let frame = NSRect::new(
        NSPoint::new(visible.origin.x + 120.0, visible.origin.y + 120.0),
        NSSize::new(640.0, 400.0),
    );
    // SAFETY: a fresh allocation on the main thread, with a valid frame, style and backing.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            mtm.alloc(),
            frame,
            NSWindowStyleMask::Titled
                | NSWindowStyleMask::Closable
                | NSWindowStyleMask::Miniaturizable
                | NSWindowStyleMask::Resizable,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    window.setTitle(&NSString::from_str(title));
    window.setCollectionBehavior(NSWindowCollectionBehavior::FullScreenPrimary);
    if std::env::var("TESSERA_LIVE_SCENARIO").as_deref() == Ok("fixed_width") {
        window.setContentMinSize(NSSize::new(frame.size.width, 200.0));
        window.setContentMaxSize(NSSize::new(frame.size.width, f64::from(f32::MAX)));
    }
    // A solid fill, so the window is unmistakable in a capture.
    window.setBackgroundColor(Some(&NSColor::systemBlueColor()));
    window.makeKeyAndOrderFront(None);
    // Ordering front constrains the frame to the main display; move it back onto its own.
    window.setFrameOrigin(frame.origin);
    #[allow(deprecated, reason = "NSApp.activate needs macOS 14")]
    app.activateIgnoringOtherApps(true);

    std::fs::write(state.join("pid"), std::process::id().to_string()).expect("the pid file");
    while state.exists() && !state.join("stop").exists() && driven() {
        for (file, hide) in [("hide", true), ("unhide", false)] {
            if std::fs::remove_file(state.join(file)).is_ok() {
                if hide {
                    app.hide(None);
                } else {
                    app.unhide(None);
                }
            }
        }
        // Real AppKit events, so the window draws and the Space transition finishes.
        let until = NSDate::dateWithTimeIntervalSinceNow(0.1);
        // SAFETY: the default mode constant is immutable; the call runs on the main thread.
        let event = unsafe {
            app.nextEventMatchingMask_untilDate_inMode_dequeue(
                NSEventMask::Any,
                Some(&until),
                NSDefaultRunLoopMode,
                true,
            )
        };
        if let Some(event) = event {
            app.sendEvent(&event);
        }
    }
    window.close();
    let _ = std::fs::remove_file(state.join("pid"));
}
