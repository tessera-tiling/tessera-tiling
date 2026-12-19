// SPDX-License-Identifier: GPL-3.0-or-later
//! The permissions page reads its state, its rules and its size from `tessera-ui`.
//!
//! * `permission_poll_uses_core_state_machine`: the grant is the core's `PermissionPageState`;
//!   asking for access while it stands asks the system for nothing (`can_request`), a missing
//!   one asks once, and the state it ends in is the core's `observe`.
//! * `permission_preview_size`: the preview PNG is as big as the window the core declares
//!   (`WindowSpec::PREFERENCES`), not a size of the preview's own.
//!
//! `harness = false`: the views only exist on the process main thread. Needs a macOS session.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::cell::Cell;
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSScreen};
    use tessera_ui::preferences::pages::permission::{PermissionPageState, PermissionProbe};
    use tessera_ui::toolkit::layout::WindowSpec;
    use tessera_ui_macos::preferences::permission::view::{Preview, render_preview};
    use tessera_ui_macos::preferences::permission::{PermissionState, content_id, permission_with};

    use crate::common::run_case;

    /// A probe that answers what the test says and counts the prompts it was asked for.
    struct Probe {
        trusted: Cell<bool>,
        grants_on_prompt: bool,
        prompts: Cell<u32>,
    }

    impl PermissionProbe for Probe {
        fn is_trusted(&self) -> bool {
            self.trusted.get()
        }
        fn is_trusted_prompting(&self) -> bool {
            self.prompts.set(self.prompts.get() + 1);
            if self.grants_on_prompt {
                self.trusted.set(true);
            }
            self.trusted.get()
        }
    }

    fn probe(trusted: bool, grants_on_prompt: bool) -> Rc<Probe> {
        Rc::new(Probe {
            trusted: Cell::new(trusted),
            grants_on_prompt,
            prompts: Cell::new(0),
        })
    }

    fn permission_poll_uses_core_state_machine() {
        // A grant that stands is not asked for again: the core says a request changes nothing.
        let held = probe(true, true);
        let grant = permission_with(held.clone());
        assert_eq!(grant.borrow().state(), PermissionState::Granted);
        grant.borrow_mut().request();
        assert_eq!(
            held.prompts.get(),
            0,
            "a granted permission asks the system for nothing"
        );

        // A missing one asks once, and the answer moves the core's state.
        let missing = probe(false, true);
        let grant = permission_with(missing.clone());
        assert_eq!(grant.borrow().state(), PermissionState::Denied);
        assert!(grant.borrow_mut().request());
        assert_eq!(missing.prompts.get(), 1);
        assert_eq!(grant.borrow().state(), PermissionState::Granted);

        // A grant that went away is revoked, not denied: the core's transition.
        missing.trusted.set(false);
        assert!(grant.borrow_mut().refresh());
        assert_eq!(grant.borrow().state(), PermissionState::Revoked);
        assert!(!grant.borrow_mut().refresh(), "revoked stays revoked");
    }

    /// The pixel size of the PNG at `path`: the IHDR chunk sits right after the signature.
    fn png_size(path: &std::path::Path) -> (u32, u32) {
        let bytes = std::fs::read(path).expect("the preview wrote its PNG");
        let word = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().expect("IHDR"));
        (word(16), word(20))
    }

    fn permission_preview_size(mtm: MainThreadMarker) {
        let dir = std::env::temp_dir().join("tessera-permission-preview-size");
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        let path = dir.join("page.png");
        let mut granted = PermissionPageState::new(&content_id());
        granted.observe(true);
        render_preview(Preview::Page(granted), "en", false, &path).expect("the preview renders");
        let spec = WindowSpec::PREFERENCES;
        let scale = NSScreen::mainScreen(mtm).map_or(1.0, |screen| screen.backingScaleFactor());
        // A point is `scale` pixels: the window the core declares, in the pixels of this screen.
        let (width, height) = png_size(&path);
        assert_eq!(
            (f64::from(width) / scale, f64::from(height) / scale),
            (f64::from(spec.width()), f64::from(spec.height())),
            "the preview is the size the core declares"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let passed = [
            run_case(
                mtm,
                "permission_poll_uses_core_state_machine",
                permission_poll_uses_core_state_machine,
            ),
            run_case(mtm, "permission_preview_size", || {
                permission_preview_size(mtm)
            }),
        ];
        if passed.contains(&false) {
            std::process::exit(1);
        }
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
