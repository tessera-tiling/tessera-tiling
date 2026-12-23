// SPDX-License-Identifier: GPL-3.0-or-later
//! A search field whose window is destroyed while its text is still held (as ibus-gtk4 holds
//! it) leaves no input-method write behind: GTK logs no critical when the main loop runs on.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::support;
use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui_gtk_toolkit::preferences::widgets::common::hold_input_method_while_realized;

static WATCHING: AtomicBool = AtomicBool::new(false);
static CRITICALS: AtomicUsize = AtomicUsize::new(0);

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_destroyed_window_with_a_search_entry_leaves_no_input_method_write() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        glib::log_set_writer_func(|level, fields| {
            if WATCHING.load(Ordering::SeqCst)
                && matches!(level, glib::LogLevel::Critical | glib::LogLevel::Error)
            {
                CRITICALS.fetch_add(1, Ordering::SeqCst);
            }
            glib::log_writer_default(level, fields)
        });
        let entry = gtk4::SearchEntry::new();
        hold_input_method_while_realized(&entry);
        let text = std::iter::successors(entry.first_child(), |c| c.next_sibling())
            .find_map(|c| c.downcast::<gtk4::Text>().ok())
            .expect("a search entry edits through a text");
        let window = gtk4::Window::builder().child(&entry).build();
        drop(entry);
        window.present();
        support::settle_until("the text to be realized", || text.is_realized());

        WATCHING.store(true, Ordering::SeqCst);
        window.destroy();
        drop(window);
        support::settle_layout();
        WATCHING.store(false, Ordering::SeqCst);

        assert_eq!(CRITICALS.load(Ordering::SeqCst), 0, "GTK logged a critical");
        drop(text);
    });
}
