// SPDX-License-Identifier: GPL-3.0-or-later
//! What the window tests share: the display check, a walk over the labels a pane draws and the
//! wait for a condition on the main loop.

use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;
pub(crate) use tessera_ui_linux_test_support::gtk::display_available;

/// The text of every label under `root`, in tree order.
pub(crate) fn label_texts(root: &gtk4::Widget) -> Vec<String> {
    let mut texts = Vec::new();
    if let Some(label) = root.downcast_ref::<gtk4::Label>() {
        texts.push(label.text().to_string());
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        texts.extend(label_texts(&widget));
        child = widget.next_sibling();
    }
    texts
}

/// Presses every closed fold header under `root` until none is left: a closed fold has no peer
/// for its body, so the controls in it exist after the reader opens it.
pub(crate) fn open_folds(root: &gtk4::Widget) {
    fn closed(widget: &gtk4::Widget, found: &mut Vec<gtk4::ToggleButton>) {
        if let Some(toggle) = widget.downcast_ref::<gtk4::ToggleButton>()
            && !toggle.is_active()
            && toggle
                .next_sibling()
                .is_some_and(|body| body.has_css_class("tessera-fold-body"))
        {
            found.push(toggle.clone());
        }
        let mut child = widget.first_child();
        while let Some(next) = child {
            closed(&next, found);
            child = next.next_sibling();
        }
    }
    for _ in 0..8 {
        let mut found = Vec::new();
        closed(root, &mut found);
        if found.is_empty() {
            return;
        }
        for toggle in found {
            toggle.emit_clicked();
        }
        while gtk4::glib::MainContext::default().iteration(false) {}
    }
}

/// The control registered under `anchor` in `pane`, as `T`; a control in a closed fold is
/// found after the folds open.
pub(crate) fn anchored<T: IsA<gtk4::Widget>>(pane: &impl IsA<gtk4::Widget>, anchor: &str) -> T {
    let find = || crate::preferences::window::find_anchor(pane.as_ref(), anchor);
    find()
        .or_else(|| {
            open_folds(pane.upcast_ref());
            find()
        })
        .unwrap_or_else(|| panic!("no control is anchored at {anchor}"))
        .downcast::<T>()
        .unwrap_or_else(|_| panic!("the control at {anchor} has another type"))
}

/// Runs the default main context until `condition` holds, or fails after five seconds.
///
/// A 10 ms recurring timeout guarantees that `iteration(true)` returns even when
/// nothing else wakes the loop, so tests do not rely on ad-hoc thread sleeps. It is
/// not `timeout_add_local`: tests run in parallel, and the local variant panics when
/// another thread owns the default context at that instant.
pub fn pump_until(what: &str, condition: impl FnMut() -> bool) {
    pump_until_within(what, condition, std::time::Duration::from_secs(5));
}

/// [`pump_until`] with an explicit budget; the timeout test needs a wait that expires now.
fn pump_until_within(what: &str, mut condition: impl FnMut() -> bool, budget: std::time::Duration) {
    let context = gtk4::glib::MainContext::default();
    let deadline = std::time::Instant::now() + budget;
    let wake = gtk4::glib::timeout_add(std::time::Duration::from_millis(10), || {
        gtk4::glib::ControlFlow::Continue
    });
    while !condition() {
        assert!(
            std::time::Instant::now() < deadline,
            "gave up after {budget:?} waiting for {what}"
        );
        context.iteration(true);
    }
    wake.remove();
}

/// The check the timeout test makes: the panic of `pump_until` holds `what`.
fn timeout_wait_check() {
    let failure = std::panic::catch_unwind(|| {
        pump_until_within(
            "the switch to flip by itself",
            || false,
            std::time::Duration::from_millis(20),
        );
    })
    .expect_err("a wait whose condition never holds fails");
    let message = failure
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| failure.downcast_ref::<&str>().copied())
        .expect("the panic carries a message");
    assert!(
        message.contains("the switch to flip by itself"),
        "the timeout names what it waited for: {message}"
    );
}

/// The timeout of `pump_until` names the condition it gave up on, so a stuck wait reads
/// as itself in the failure instead of as a bare deadline. No display: with no display
/// no `gtk4::test_synced` runs, nothing holds the default main context, and the wait
/// drives it directly; with a display the test_synced pool holds that context for its
/// own thread, so only a call on that thread can iterate it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn pump_until_names_what_it_waited_for_on_timeout() {
    if std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some() {
        gtk4::test_synced(timeout_wait_check);
    } else {
        timeout_wait_check();
    }
}

/// A registered application with a process-unique id: a closed window's application unexports
/// from the session bus only once GTK finalizes it, so reopening the same id at once fails.
pub(crate) fn test_application() -> gtk4::Application {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static OPENED: AtomicUsize = AtomicUsize::new(0);
    let app = gtk4::Application::builder()
        .application_id(format!(
            "app.tesseratiling.test.window.n{}",
            OPENED.fetch_add(1, Ordering::Relaxed)
        ))
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk4::gio::Cancellable>)
        .expect("the test application registers");
    app
}

/// The widget the window of the preferences shows for `section`: its frame in the stack.
pub(crate) fn page_of(window: &gtk4::ApplicationWindow, section: SectionId) -> gtk4::Widget {
    super::widgets::common::find_where(window.upcast_ref(), &|widget| {
        widget
            .downcast_ref::<gtk4::Stack>()
            .is_some_and(|stack| stack.child_by_name(section.id()).is_some())
    })
    .and_downcast::<gtk4::Stack>()
    .and_then(|stack| stack.child_by_name(section.id()))
    .expect("the window holds a page for the section")
}
