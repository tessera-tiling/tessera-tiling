// SPDX-License-Identifier: GPL-3.0-or-later
//! An invisible test window that takes the real mouse fails the program that opened it.

#[cfg(target_os = "macos")]
mod native {
    #![allow(unsafe_code)]

    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{NSBackingStoreType, NSWindow, NSWindowStyleMask};
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    use crate::common;

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        // One point, far from every screen: no click of a person can land on it.
        let place = NSRect::new(NSPoint::new(-10_000.0, -10_000.0), NSSize::new(1.0, 1.0));
        // SAFETY: a plain borderless window on the main thread, closed below.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                place,
                NSWindowStyleMask::Borderless,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(false);
        window.orderFrontRegardless();
        common::spin();
        assert!(!common::the_person_kept_the_mac());

        common::make_invisible(&window);
        common::spin();
        assert!(common::the_person_kept_the_mac());
        window.close();
    }
}

#[cfg(target_os = "macos")]
pub use native::main as run;
