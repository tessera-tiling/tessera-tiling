// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut hint of the navigation search shows from the core query: typing sends the text
//! to the core as an edit, and setting the core query alone changes the hint.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_nav_hint`.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui_gtk_toolkit::preferences::NavigationShell;

fn hint_of(shell: &NavigationShell) -> gtk4::Widget {
    let overlay = shell.search.parent().expect("overlay");
    overlay.last_child().expect("hint overlay child")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hint_follows_the_core_query() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let localizer = Rc::new(Localizer::with_locale("en"));
        let index = build_search_index(&localizer);
        let shell =
            NavigationShell::build(localizer, index, SectionId::Application, |_| {}, |_| {});
        let hint = hint_of(&shell);
        let check_hint = || {
            assert_eq!(
                hint.is_visible(),
                shell.state.borrow().overlay_hint_visible()
            );
        };
        check_hint();

        shell.search.set_text("mouse");
        assert_eq!(shell.state.borrow().query(), "mouse");
        check_hint();

        shell.search.set_text("");
        assert!(shell.state.borrow().query().is_empty());
        check_hint();

        // The core state alone drives it: no typing.
        shell.set_query("x");
        check_hint();
        shell.set_query("");
        check_hint();
    });
}
