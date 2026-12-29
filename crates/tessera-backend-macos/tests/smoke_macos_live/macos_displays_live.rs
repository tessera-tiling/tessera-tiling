// SPDX-License-Identifier: GPL-3.0-or-later
//! Real `NSScreen` / `CoreGraphics` smoke for `AxClient::displays`: id, name, scale, work area,
//! primary and built-in flag of every snapshot match what AppKit reports for the same screen.
//!
//! Needs no TCC grant (no Accessibility, no Screen Recording), but talks to the real window
//! server, so it only runs with `--ignored`:
//! `cargo test -p tessera-backend-macos --test macos_displays_live -- --ignored --nocapture`.
//! `harness = false`: `NSScreen` is main-thread only, and libtest runs tests off the main
//! thread, where `displays()` correctly answers `OffMainThread`. It does not change the
//! resolution or the monitor set; hotplug and several monitors stay a host smoke.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use objc2::MainThreadMarker;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::NSScreen;
    use objc2_core_graphics::{CGDisplayIsBuiltin, CGMainDisplayID};
    use objc2_foundation::{NSNumber, NSString};
    use tessera_backend::output_id_from_identity;
    use tessera_backend_macos::client::{AxClient, SystemAxClient};
    use tessera_core::geometry::RationalScale;

    use crate::common::top_left;

    pub fn main() {
        if !std::env::args().any(|a| a == "--ignored") {
            println!(
                "macos_displays_live: ignored (talks to the real window server); pass --ignored"
            );
            tessera_backend_test_support::live_session::mark_unrun(
                "pass --ignored to access the window server",
            );
            return;
        }
        let mtm = MainThreadMarker::new().expect("runs on the main thread (harness = false)");
        let screens = NSScreen::screens(mtm);
        // The first screen is the one with the menu bar: the origin of AppKit's global space.
        let primary_height = screens.firstObject().expect("a screen").frame().size.height;

        let client = SystemAxClient::new();
        let displays = client.displays().expect("displays");
        for d in &displays {
            println!("{d:?}");
        }
        assert_eq!(
            displays.len(),
            screens.len(),
            "one snapshot per AppKit screen (mirror sets count once)"
        );
        assert_eq!(displays.iter().filter(|d| d.primary).count(), 1);

        let number_key = NSString::from_str("NSScreenNumber");
        for screen in &screens {
            let id = screen
                .deviceDescription()
                .objectForKey(&number_key)
                .and_then(|v| {
                    let v: &AnyObject = &v;
                    v.downcast_ref::<NSNumber>().map(NSNumber::unsignedIntValue)
                })
                .expect("NSScreenNumber");
            let full = top_left(screen.frame(), primary_height);
            let d = displays
                .iter()
                .find(|d| d.full_area == full)
                .unwrap_or_else(|| {
                    panic!("no snapshot has the full area {full:?} of display {id}")
                });
            let factor = screen.backingScaleFactor();
            assert_eq!(d.name, screen.localizedName().to_string(), "name of {id}");
            assert_eq!(
                d.work_area,
                Ok(top_left(screen.visibleFrame(), primary_height)),
                "work area of {id}"
            );
            assert_eq!(
                d.scale,
                Ok(RationalScale::from_factor(factor).expect("scale"))
            );
            assert_eq!(d.scale.expect("scale").as_f64(), factor);
            assert_eq!(d.primary, id == CGMainDisplayID(), "primary flag of {id}");
            assert_eq!(d.builtin, CGDisplayIsBuiltin(id), "built-in flag of {id}");
            let uuid = d.uuid.as_deref().expect("a display UUID");
            assert_eq!(
                d.output_id,
                output_id_from_identity(Some(uuid), Some(d.name.as_str()))
                    .expect("display identity"),
                "id of {id}"
            );
            let work = d.work_area.expect("work area");
            assert!(
                work.width() <= full.width() && work.height() <= full.height(),
                "the work area lies inside the screen"
            );
        }
        let again = client.displays().expect("displays");
        assert_eq!(
            displays.iter().map(|d| d.output_id).collect::<Vec<_>>(),
            again.iter().map(|d| d.output_id).collect::<Vec<_>>(),
            "ids are stable across reads"
        );
        println!("macos_displays_live: ok ({} display(s))", displays.len());
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
