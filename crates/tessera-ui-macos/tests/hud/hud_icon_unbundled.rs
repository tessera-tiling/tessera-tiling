// SPDX-License-Identifier: GPL-3.0-or-later
//! Unbundled runs (`cargo run`, `cargo test`) draw the shipped SVG app icon,
//! never the bundle icon: the `bundled` check in `src/peers/picture.rs` falls
//! back to the shipped SVG when the process has no bundle identifier.
//!
//! `harness = false`: AppKit images decode on the process main thread, which
//! libtest never gives a test. Needs macOS; what the HUD looks like with the
//! icon needs an eye on a real Mac (task 4.14 acceptance: run the HUD from
//! `cargo run`, not bundled).

#[cfg(target_os = "macos")]
mod native {
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::NSImage;
    use objc2_foundation::{NSBundle, NSData};
    use tessera_ui_macos::peers::tessera_icon_for_native_test;

    fn the_unbundled_process_draws_the_shipped_svg(mtm: MainThreadMarker) {
        // The test runner has no bundle identifier, so the provider must take
        // the fallback branch it takes for `cargo run`.
        assert!(
            NSBundle::mainBundle().bundleIdentifier().is_none(),
            "the test process runs unbundled"
        );
        let got = tessera_icon_for_native_test(mtm).expect("an icon without a bundle");
        let want = NSImage::initWithData(
            NSImage::alloc(),
            &NSData::with_bytes(tessera_ui::ICON_SVG.as_bytes()),
        )
        .expect("the shipped SVG decodes");
        // shortcut: same decode, same bytes — the fallback returned the shipped icon.
        assert_eq!(
            got.TIFFRepresentation(),
            want.TIFFRepresentation(),
            "the unbundled icon is the shipped SVG"
        );
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        the_unbundled_process_draws_the_shipped_svg(mtm);
        println!("test the_unbundled_process_draws_the_shipped_svg ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
