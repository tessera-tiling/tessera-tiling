// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! The window contract of the AppKit window: the scripted scenario of the kit runs against the
//! native window (sidebar, sheet, toast, timers), and its observations must equal the
//! reference's. A window that restates a core value (the toast lifetime, the section order)
//! fails the step that sees it.
//!
//! A case of `native_views` (`harness = false`): the window only exists on the process main
//! thread; it needs a macOS session.

use crate::common;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use tessera_ui::SectionId;
use tessera_ui::preferences::window_controller::{
    TimerId, WindowCommand, WindowController, WindowHost,
};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui_macos::MacHarness;
use tessera_ui_test_support::conformance::{WindowHarness, assert_window_conforms};

fn harness() -> MacHarness {
    let model = || common::mac_model(&tessera_i18n::Localizer::with_locale("en"));
    MacHarness::new(Rc::new(model), Rc::new(|_| Ok(()))).invisible()
}

/// The native window, with one core value restated when a flag asks for it, as a provider that
/// kept its own rule would.
struct Mutated {
    inner: MacHarness,
    toast_lifetime: bool,
    section_order: bool,
}

impl WindowHost for Mutated {
    fn apply(&mut self, command: WindowCommand) {
        let command = match command {
            WindowCommand::ArmTimer(id, _) if self.toast_lifetime => {
                WindowCommand::ArmTimer(id, Duration::from_secs(1))
            }
            other => other,
        };
        self.inner.apply(command);
    }
}

impl WindowHarness for Mutated {
    fn visible(&self) -> bool {
        self.inner.visible()
    }
    fn section(&self) -> Option<SectionId> {
        self.inner.section()
    }
    fn toast_shown(&self) -> bool {
        self.inner.toast_shown()
    }
    fn question_open(&self) -> bool {
        self.inner.question_open()
    }
    fn focused(&self) -> Option<NodeId> {
        self.inner.focused()
    }
    fn armed(&self) -> Vec<TimerId> {
        self.inner.armed()
    }
    fn narrow(&self) -> bool {
        self.inner.narrow()
    }
    fn toast_lifetime(&self) -> Option<Duration> {
        self.inner.toast_lifetime()
    }
    fn sidebar_order(&self) -> Vec<SectionId> {
        let mut order = self.inner.sidebar_order();
        if self.section_order {
            order.reverse();
        }
        order
    }
}

fn the_native_window_conforms() {
    let mut host = Mutated {
        inner: harness(),
        toast_lifetime: false,
        section_order: false,
    };
    let mut window: WindowController = host.inner.controller();
    assert_window_conforms(&mut window, &mut host);
}

fn a_window_that_restates_a_core_value_fails_the_kit() {
    for (toast_lifetime, section_order) in [(true, false), (false, true)] {
        let mut host = Mutated {
            inner: harness(),
            toast_lifetime,
            section_order,
        };
        let mut window = host.inner.controller();
        let failed = catch_unwind(AssertUnwindSafe(|| {
            assert_window_conforms(&mut window, &mut host);
        }))
        .is_err();
        assert!(
            failed,
            "the kit missed a window that restates its toast lifetime ({toast_lifetime}) or its section order ({section_order})"
        );
        common::close_all(MainThreadMarker::new().expect("the runner owns the main thread"));
    }
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let results = [
        common::run_case(
            mtm,
            "the_native_window_conforms",
            the_native_window_conforms,
        ),
        common::run_case(
            mtm,
            "a_window_that_restates_a_core_value_fails_the_kit",
            a_window_that_restates_a_core_value_fails_the_kit,
        ),
    ];
    common::finish(&results);
}
