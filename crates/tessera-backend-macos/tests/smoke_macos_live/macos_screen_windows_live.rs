// SPDX-License-Identifier: GPL-3.0-or-later
//! Real `CGWindowListCopyWindowInfo` smoke for `AxClient::screen_windows`: two windows of this
//! process show up with the frame the window server holds (top-left origin, so AppKit's
//! bottom-left Y is flipped) and in front-to-back order.
//!
//! Needs no TCC grant (geometry, layer and owner come without Screen Recording), but opens two
//! transparent, click-through windows in the real session, so it only runs with `--ignored`:
//! `cargo test -p tessera-backend-macos --test macos_screen_windows_live -- --ignored --nocapture`.
//! `harness = false`: `NSWindow` is main-thread only, and libtest runs tests off the main thread.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::time::{Duration, Instant};

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSScreen, NSWindow,
        NSWindowStyleMask,
    };
    use objc2_core_foundation::{CFRunLoop, kCFRunLoopDefaultMode};
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use tessera_backend_macos::client::{AxClient, SystemAxClient};

    use crate::common::top_left;

    /// Odd sizes no real window has, so the frame alone names the window.
    const BACK: (f64, f64) = (301.0, 203.0);
    const FRONT: (f64, f64) = (307.0, 211.0);

    /// A borderless, invisible, click-through window with its lower-left corner at `(x, y)` in
    /// AppKit's global space, ordered to the front of its level.
    fn open(mtm: MainThreadMarker, x: f64, y: f64, (w, h): (f64, f64)) -> Retained<NSWindow> {
        let frame = NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
        // SAFETY: a fresh allocation on the main thread, with a valid frame, style and backing.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                mtm.alloc(),
                frame,
                NSWindowStyleMask::Borderless,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        window.orderFrontRegardless();
        window
    }

    pub fn main() {
        if !std::env::args().any(|a| a == "--ignored") {
            println!(
                "macos_screen_windows_live: ignored (opens windows in the real session); pass --ignored"
            );
            tessera_backend_test_support::live_session::mark_unrun(
                "pass --ignored to open windows",
            );
            return;
        }
        let mtm = MainThreadMarker::new().expect("runs on the main thread (harness = false)");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let screens = NSScreen::screens(mtm);
        let primary = screens.firstObject().expect("a screen").frame();
        let visible = screens.firstObject().expect("a screen").visibleFrame();
        // Well inside the work area of the menu-bar screen, overlapping each other.
        let (x, y) = (visible.origin.x + 120.0, visible.origin.y + 160.0);
        let _back = open(mtm, x, y, BACK);
        let _front = open(mtm, x + 40.0, y + 40.0, FRONT);

        // AppKit: bottom-left origin on the primary screen. Window server: top-left.
        let want_back = top_left(
            NSRect::new(NSPoint::new(x, y), NSSize::new(BACK.0, BACK.1)),
            primary.size.height,
        );
        let want_front = top_left(
            NSRect::new(
                NSPoint::new(x + 40.0, y + 40.0),
                NSSize::new(FRONT.0, FRONT.1),
            ),
            primary.size.height,
        );

        let me = std::process::id();
        let client = SystemAxClient::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        let list = loop {
            let list = client.screen_windows().expect("the window server answers");
            let ours = |frame| list.iter().position(|w| w.pid == me && w.frame == frame);
            if ours(want_back).is_some() && ours(want_front).is_some() {
                break list;
            }
            if Instant::now() > deadline {
                for w in &list {
                    println!("pid={} frame={:?}", w.pid, w.frame);
                }
                panic!("our windows never appeared: want {want_back:?} and {want_front:?}");
            }
            // The window server only hears of a window once the main run loop has turned.
            // SAFETY: reading an immutable CF constant.
            CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, 0.1, false);
        };
        let at = |frame| {
            list.iter()
                .position(|w| w.pid == me && w.frame == frame)
                .expect("listed")
        };
        println!(
            "{} windows; back at {}, front at {}",
            list.len(),
            at(want_back),
            at(want_front)
        );
        assert!(at(want_front) < at(want_back), "front to back order");
        assert!(
            list.iter()
                .all(|w| w.frame.width() >= 1 && w.frame.height() >= 1),
            "no empty frame is listed"
        );
        println!("macos_screen_windows_live: ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
