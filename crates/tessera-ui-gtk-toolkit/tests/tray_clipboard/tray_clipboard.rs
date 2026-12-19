// SPDX-License-Identifier: GPL-3.0-or-later
//! The provider's clipboard copy for the tray: it reports success only once the
//! text is on the clipboard.
//!
//! Run under the virtual display:
//! the `x11-bare` live session runs `cargo test -p tessera-ui-gtk --test tray_clipboard`.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::{ApplicationHandle, UiRuntimeFailure};
use tessera_ui_gtk_toolkit::GtkRuntimeAdapter;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_copy_that_took_effect_is_reported_after_the_text_is_on_the_clipboard() {
    gtk4::test_synced(|| {
        let application = ApplicationHandle::from_runtime_with_clipboard(GtkRuntimeAdapter::new(
            Rc::new(PlainLook),
        ));
        let outcome: Rc<RefCell<Option<Result<(), UiRuntimeFailure>>>> = Rc::default();
        let slot = Rc::clone(&outcome);

        application.copy_to_clipboard("tray report", move |result| {
            *slot.borrow_mut() = Some(result);
        });

        assert!(
            crate::support::wait_until(|| outcome.borrow().is_some()),
            "the copy is answered"
        );
        let display = gtk4::gdk::Display::default().expect("a display");
        let kept = display.clipboard().is_local();
        if display.type_().name() == "GdkWaylandDisplay" {
            // A Wayland compositor may cancel an offer made without an input serial, which a
            // tray click lacks: the copy is then reported as not kept, never as done.
            let expected = if kept {
                Ok(())
            } else {
                Err(tessera_ui::ClipboardFailure::NotKept.failure(String::new()))
            };
            assert_eq!(*outcome.borrow(), Some(expected));
        } else {
            assert_eq!(*outcome.borrow(), Some(Ok(())));
            assert!(kept, "the text is still offered");
        }
    });
}
