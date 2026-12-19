// SPDX-License-Identifier: GPL-3.0-or-later
//! The Mouse page while the session reaches no window manager (the GNOME extension is
//! missing): its four switches are insensitive and carry the localized reason; with a
//! reachable backend they stay usable.
//!
//! Needs a display: the `x11-bare` live session runs `cargo test -p tessera-ui-gtk --test
//! preferences_window mouse_unreachable:: -- --test-threads=1`.

use std::rc::Rc;

use crate::support::{OpenPreferences, find_named, section_stack, settle, unreachable_backend};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::BackendFacts;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

const SWITCHES: [&str; 4] = [
    "mouse.follows-focus",
    "mouse.focus-follows-mouse",
    "mouse.swaps-windows",
    "mouse.resizes-windows",
];

fn mouse_page(id: &str, backend: Option<BackendFacts>) -> (OpenPreferences, gtk4::Widget) {
    let open = OpenPreferences::builder(Rc::new(PlainLook))
        .id(&format!("mouseUnreachable.{id}"))
        .model(move |model| model.debug.backend.clone_from(&backend))
        .open();
    section_stack(open.window.upcast_ref()).set_visible_child_name(SectionId::Mouse.id());
    settle();
    let page = open.page(SectionId::Mouse);
    (open, page)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_unreachable_manager_disables_the_four_mouse_switches_with_the_reason() {
    gtk4::test_synced(|| {
        let reason = Localizer::with_locale("en").text("ui-control-unavailable-unreachable");
        let backend = unreachable_backend();
        let (_open, page) = mouse_page("off", Some(backend));
        for anchor in SWITCHES {
            let switch =
                find_named(&page, anchor).unwrap_or_else(|| panic!("{anchor} is not on the page"));
            assert!(!switch.is_sensitive(), "{anchor} must be insensitive");
            assert_eq!(
                switch.tooltip_text().as_deref(),
                Some(reason.as_str()),
                "{anchor} carries the reason"
            );
        }
        // `_open` destroys the window on drop.
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_session_without_backend_facts_keeps_the_mouse_switches_usable() {
    gtk4::test_synced(|| {
        let (_open, page) = mouse_page("on", None);
        for anchor in SWITCHES {
            let switch =
                find_named(&page, anchor).unwrap_or_else(|| panic!("{anchor} is not on the page"));
            assert!(switch.is_sensitive(), "{anchor} must stay sensitive");
        }
        // `_open` destroys the window on drop.
    });
}
