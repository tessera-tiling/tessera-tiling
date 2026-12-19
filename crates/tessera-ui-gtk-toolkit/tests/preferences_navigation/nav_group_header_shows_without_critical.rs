// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use support::{settle_for, wait_until};

use gtk4::glib;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui_gtk_toolkit::preferences::NavigationShell;

static CRITICALS: AtomicUsize = AtomicUsize::new(0);

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_navigation_list_shows_its_group_headers_without_a_critical() {
    gtk4::test_synced(|| {
        glib::log_set_writer_func(|level, fields| {
            if level == glib::LogLevel::Critical {
                CRITICALS.fetch_add(1, Ordering::SeqCst);
            }
            glib::log_writer_default(level, fields)
        });
        gtk4::init().expect("GTK display is available");

        let localizer = Rc::new(Localizer::with_locale("en"));
        let index = build_search_index(&localizer);
        let shell = NavigationShell::build(localizer, index, SectionId::all()[0], |_| {}, |_| {});
        let window = gtk4::Window::builder()
            .title("nav group headers")
            .child(&shell.root)
            .build();
        window.present();
        assert!(wait_until(|| window.is_visible()));
        settle_for(5, Duration::from_millis(10));

        let headers = (0..)
            .map_while(|i| shell.list.row_at_index(i))
            .filter(|row| row.header().is_some())
            .count();
        assert!(headers > 0, "the navigation list renders its group headers");
        assert_eq!(
            CRITICALS.load(Ordering::SeqCst),
            0,
            "showing the navigation list emits no Gtk-CRITICAL"
        );
        window.destroy();
    })
}
