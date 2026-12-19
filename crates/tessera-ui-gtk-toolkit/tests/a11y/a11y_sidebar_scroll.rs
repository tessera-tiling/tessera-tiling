// SPDX-License-Identifier: GPL-3.0-or-later
//! The plain sidebar scrolls vertically, as the libadwaita one does (WCAG 1.4.10, 1.4.4, 2.4.11).
//!
//! Search results are not capped, and a one-letter query matches nearly every label. With the
//! vertical policy `Never` the sidebar asked for the full height of its content, so the window's
//! minimum height outgrew the screen and Close and the feedback were clipped while Tab still
//! reached them.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test a11y a11y_sidebar_scroll::`.

use crate::support;

use std::rc::Rc;
use std::time::Duration;

use crate::support::{find_named_as, settle_for};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::layout::SIDEBAR_MAX_MINIMUM_HEIGHT;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_plain_sidebar_minimum_height_does_not_grow_with_the_search_results() {
    // The wide form needs a screen the 1120 px window fits: a bare `xvfb-run` screen is 640 px
    // and the window is held to the monitor, so it opens in the compact form without the field.
    if !crate::test_env::require_profile(
        "the_plain_sidebar_minimum_height_does_not_grow_with_the_search_results",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let localizer = Localizer::with_locale("en");
        // The wide form, the one with the sidebar and the search field: the default window is
        // narrow enough for the compact form, which holds the section selector alone.
        let open = support::OpenPreferences::builder(Rc::new(PlainLook))
            .id("a11y_sidebar_scroll")
            .size(1120, 780)
            .open();
        let window = open.window.clone();

        // The popovers of the choice rows carry their own search entries: pick the navigation's.
        let search = support::navigation_search(
            window.upcast_ref(),
            &localizer.text("ui-nav-search-placeholder"),
        );
        // The field filters only once it is on screen.
        assert!(
            support::wait_until(|| search.is_mapped()),
            "the search field is on screen"
        );
        search.set_text("e");
        settle_for(25, Duration::from_millis(10));

        let results: gtk4::ListBox = find_named_as(window.upcast_ref(), "search-results")
            .expect("the window has the results list");
        assert!(results.is_visible(), "the query lists results");
        // The results scroll in their own capped area above the sections.
        let results_area = results
            .ancestor(gtk4::ScrolledWindow::static_type())
            .and_downcast::<gtk4::ScrolledWindow>()
            .expect("the results sit in a scrolled area");
        assert_eq!(
            results_area.vscrollbar_policy(),
            gtk4::PolicyType::Automatic,
            "the results scroll vertically"
        );
        let (results_minimum, _, _, _) = results_area.measure(gtk4::Orientation::Vertical, -1);
        assert!(
            results_minimum <= SIDEBAR_MAX_MINIMUM_HEIGHT,
            "the results ask for at least {results_minimum} px"
        );

        // The sidebar of the sections scrolls and takes the height it is given; the tree
        // realizes it as a column (the tinted sidebar) that holds the scrolled sections.
        let sidebar = support::sections_list(window.upcast_ref())
            .expect("the window has its section list")
            .ancestor(gtk4::ScrolledWindow::static_type())
            .and_downcast::<gtk4::ScrolledWindow>()
            .expect("the navigation sits in a scrolled sidebar");
        let mut column = sidebar.parent();
        while column
            .as_ref()
            .is_some_and(|widget| !widget.has_css_class("tessera-sidebar"))
        {
            column = column.and_then(|widget| widget.parent());
        }
        assert!(
            column.is_some(),
            "the scrolled sections sit in the tinted sidebar"
        );
        assert_eq!(
            sidebar.vscrollbar_policy(),
            gtk4::PolicyType::Automatic,
            "the sidebar scrolls vertically"
        );
        assert!(
            sidebar.property::<bool>("vexpand"),
            "the sidebar takes the height it is given"
        );
        let (minimum, _, _, _) = sidebar.measure(gtk4::Orientation::Vertical, -1);
        assert!(
            minimum <= SIDEBAR_MAX_MINIMUM_HEIGHT,
            "the sidebar asks for at least {minimum} px with the results open"
        );
        window.destroy();
    });
}
