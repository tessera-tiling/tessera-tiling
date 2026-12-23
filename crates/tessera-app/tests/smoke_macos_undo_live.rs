// SPDX-License-Identifier: GPL-3.0-or-later
//! Undo of a setting on the macOS desktop (`tessera_app_test_support::undo_live`). It presses the
//! controls of its own AppKit window directly, and that window is transparent: no mouse or key
//! event reaches the desktop of the logged-in person.
//!
//! With Accessibility trust (the Smoke bundle, see the root `AGENTS.md`) the session is the real
//! one and tiles two windows of the test and no other window. Without it the session tiles fake
//! windows, so the window and the file are proven and the places of real windows are `UNRUN`. The
//! test reads the trust and never asks for it.
//!
//! `harness = false`: AppKit answers only on the process main thread, which libtest never gives
//! a test. Needs a logged-in session.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod live {
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{NSAccessibility, NSApplication, NSButton, NSSlider, NSView, NSWindow};
    use tessera_app_test_support::undo_live::{Desk, GapPage, TITLES, undo_moves_the_windows_back};
    use tessera_backend_macos::client::{AxClient, SystemAxClient};
    use tessera_backend_test_support::own_windows::OwnWindows;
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

    pub fn main() {
        const TEST: &str = "macos_undo_of_the_gap_moves_the_windows_back";
        let words = Localizer::with_locale("en");
        let page = AppKitPage {
            main: MainThreadMarker::new().expect("the process main thread"),
            gap: words.text("ui-label-window-margin-size"),
            undo: words.text("ui-toast-undo"),
        };
        let runtime = Rc::new(tessera_ui_macos::AppKitRuntimeAdapter::new());
        let client = SystemAxClient::new();
        let result = if client.is_process_trusted() {
            let mut windows = OwnWindows::default();
            let own = windows.open(&TITLES);
            let desk = Desk::live().expect("the macOS session");
            let result = undo_moves_the_windows_back(runtime, &desk, page, move || {
                let listed = client.windows().ok()?;
                TITLES
                    .iter()
                    .map(|title| {
                        listed
                            .iter()
                            .find(|window| window.pid == Some(own) && window.title == *title)
                            .map(|window| window.frame)
                    })
                    .collect()
            });
            drop(windows);
            result
        } else {
            tessera_app_test_support::test_env::skip(
                "macos_undo_moves_real_windows_back",
                "this process has no Accessibility trust; fake windows stand in",
            );
            let (desk, frames) = Desk::fake();
            undo_moves_the_windows_back(runtime, &desk, page, frames)
        };
        match result {
            Ok(()) => {
                println!("test {TEST} ... ok");
                println!("test result: ok. 1 passed; 0 failed");
            }
            Err(reason) => panic!("{reason}"),
        }
    }
}

#[cfg(target_os = "macos")]
fn main() {
    live::main();
}

#[cfg(not(target_os = "macos"))]
fn main() {
    tessera_ui_test_support::test_support::test_env::unrun(
        "smoke_macos_undo_live",
        "macOS",
        "needs macOS",
    );
}
