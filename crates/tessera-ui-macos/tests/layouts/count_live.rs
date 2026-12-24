// SPDX-License-Identifier: GPL-3.0-or-later
//! The number of main windows (`tessera_app_test_support::count_live`) in the AppKit window. The
//! window is transparent and gets its events from the test alone; the session tiles fake windows,
//! because the desktop belongs to the logged-in person.

use std::rc::Rc;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSStepper, NSTextField, NSWindow,
};
use tessera_app_test_support::count_live::{CountPage, End, count_moves_the_windows};
use tessera_app_test_support::undo_live::Desk;
use tessera_i18n::Localizer;

use crate::input::{click, named, press_return, type_in};

struct AppKitPage {
    main: MainThreadMarker,
    name: String,
}

impl AppKitPage {
    /// The box of the number and the window that shows it.
    fn field(&self) -> Option<(Retained<NSWindow>, Retained<NSTextField>)> {
        NSApplication::sharedApplication(self.main)
            .windows()
            .iter()
            .filter(|window| window.isVisible())
            .find_map(|window| {
                window.setAlphaValue(0.0);
                let field = named(&window, &self.name)?;
                Some((window, field))
            })
    }
}

impl CountPage for AppKitPage {
    fn shown_count(&self) -> Option<u32> {
        self.field()?.1.stringValue().to_string().parse().ok()
    }

    fn press(&mut self, more: bool, _: Option<(i32, i32)>) -> bool {
        let Some((window, _)) = self.field() else {
            return false;
        };
        let Some(arrows) = named::<NSStepper>(&window, &self.name) else {
            return false;
        };
        click(&window, &arrows, 0.5, if more { 0.75 } else { 0.25 });
        true
    }

    fn has_box(&self) -> bool {
        true
    }

    fn type_in(&mut self, count: u32, end: End, _: Option<(i32, i32)>) -> bool {
        let Some((window, field)) = self.field() else {
            return false;
        };
        type_in(&window, &field, &count.to_string());
        match end {
            End::Return => press_return(&window),
            End::Leave => {
                window.makeFirstResponder(None);
            }
        }
        true
    }
}

pub fn run() {
    let main = MainThreadMarker::new().expect("the process main thread");
    let agent = NSApplicationActivationPolicy::Accessory;
    NSApplication::sharedApplication(main).setActivationPolicy(agent);
    let page = AppKitPage {
        main,
        name: Localizer::with_locale("en").text("ui-label-main-pane-count"),
    };
    let runtime = Rc::new(tessera_ui_macos::AppKitRuntimeAdapter::new());
    crate::common::grant(&runtime);
    let (desk, frames) = Desk::fake();
    // The third window is alone on the other monitor.
    let frames = move || {
        frames().map(|mut frames| {
            frames.truncate(2);
            frames
        })
    };
    assert_eq!(
        count_moves_the_windows("macOS (AppKit), fake windows", runtime, &desk, page, frames),
        Ok(())
    );
}
