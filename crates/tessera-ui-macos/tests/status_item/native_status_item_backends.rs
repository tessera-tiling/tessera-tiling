// SPDX-License-Identifier: GPL-3.0-or-later
//! Real `NSStatusItem` menu behaviour, run on the main thread inside a live `NSApplication` loop.
//! Needs a logged-in macOS session; it creates a menu-bar item for about a second per scenario
//! and removes it.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("native_status_item_support.rs");
    include!("native_status_item_runner.rs");

    /// Tracking of any other `NSMenu` of the process must not hold the status menu targets.
    fn foreign_menu_tracking_is_ignored(backend: &Backend) {
        let name = "foreign_menu_tracking_is_ignored";
        let mtm = MainThreadMarker::new().expect("main thread");
        backend
            .publish(
                TrayIcon::Enabled,
                &menu(
                    "",
                    vec![entry("toggle", "Toggle", TrayAction::ToggleTiling)],
                ),
                &english(),
            )
            .unwrap_or_else(|error| fail(name, &format!("publish: {error:?}")));
        let ours = backend
            .attached_menu()
            .unwrap_or_else(|| fail(name, "no menu attached"));
        let foreign = NSMenu::new(mtm);
        let center = NSNotificationCenter::defaultCenter();
        // SAFETY: AppKit's notification-name constants, never mutated.
        let (begin, end) = unsafe {
            (
                NSMenuDidBeginTrackingNotification,
                NSMenuDidEndTrackingNotification,
            )
        };
        let post = |name_: &NSNotificationName, menu: &NSMenu| {
            // SAFETY: `menu` is a live object; no userInfo is needed.
            unsafe { center.postNotificationName_object(name_, Some(menu)) };
        };
        let check = |condition: bool, message: &str| {
            if !condition {
                fail(name, message);
            }
        };
        post(begin, &foreign);
        check(!backend.is_tracking(), "foreign begin set tracking");
        post(begin, &ours);
        check(backend.is_tracking(), "own begin not tracked");
        post(end, &foreign);
        check(backend.is_tracking(), "foreign end cleared tracking");
        post(end, &ours);
        check(!backend.is_tracking(), "own end not cleared");
        backend
            .remove()
            .unwrap_or_else(|error| fail(name, &format!("remove: {error:?}")));
        pass(name);
    }

    /// Two backends own two status items: each keeps its own menu, tooltip and sink, and
    /// removing one leaves the other on the bar.
    fn two_backends_keep_their_own_items(backend: &Backend, fired: &Fired) {
        let name = "two_backends_keep_their_own_items";
        let other = NativeStatusBarBackend::new(DrawnValues::DEFAULT);
        let other_fired: Fired = Arc::default();
        let other_sink = Arc::clone(&other_fired);
        other.set_action_sink(Arc::new(move |action| {
            other_sink.lock().unwrap().push(action)
        }));
        fired.lock().unwrap().clear();
        backend
            .publish(
                TrayIcon::Enabled,
                &menu(
                    "ours",
                    vec![entry("ours", "Ours", TrayAction::OpenPreferences)],
                ),
                &english(),
            )
            .unwrap_or_else(|error| fail(name, &format!("publish: {error:?}")));
        other
            .publish(
                TrayIcon::Disabled,
                &menu(
                    "theirs",
                    vec![entry("theirs", "Theirs", TrayAction::ToggleTiling)],
                ),
                &english(),
            )
            .unwrap_or_else(|error| fail(name, &format!("publish other: {error:?}")));
        let tooltips = (backend.button_tooltip(), other.button_tooltip());
        if tooltips != (Some("ours".to_owned()), Some("theirs".to_owned())) {
            fail(name, &format!("tooltips {tooltips:?}"));
        }
        let ours = backend
            .attached_menu()
            .unwrap_or_else(|| fail(name, "no menu attached"));
        let theirs = other
            .attached_menu()
            .unwrap_or_else(|| fail(name, "no other menu attached"));
        if std::ptr::eq(&*ours, &*theirs) {
            fail(name, "the backends share one menu");
        }
        ours.performActionForItemAtIndex(0);
        theirs.performActionForItemAtIndex(0);
        let got = (
            fired.lock().unwrap().clone(),
            other_fired.lock().unwrap().clone(),
        );
        if got
            != (
                vec![TrayAction::OpenPreferences],
                vec![TrayAction::ToggleTiling],
            )
        {
            fail(name, &format!("fired {got:?}"));
        }
        other
            .remove()
            .unwrap_or_else(|error| fail(name, &format!("remove other: {error:?}")));
        if backend.attached_menu().is_none() || other.attached_menu().is_some() {
            fail(name, "removing one backend touched the other's item");
        }
        backend
            .remove()
            .unwrap_or_else(|error| fail(name, &format!("remove: {error:?}")));
        pass(name);
    }

    fn run_all(backend: &Backend, fired: &Fired) {
        foreign_menu_tracking_is_ignored(backend);
        two_backends_keep_their_own_items(backend, fired);
    }

    pub fn main() {
        run_native(run_all);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
