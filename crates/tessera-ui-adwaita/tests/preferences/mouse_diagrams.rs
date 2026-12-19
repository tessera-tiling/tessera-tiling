// SPDX-License-Identifier: GPL-3.0-or-later
//! The Mouse page in libadwaita keeps the picture of what each row does beside it, as the other
//! looks and the prototype do: every picture is on screen with a size, not folded away.
//!
//! Needs a display:
//! the `x11` live session runs `env TESSERA_REQUIRE_ADWAITA=1 cargo test -p tessera-ui-adwaita --test preferences mouse_diagrams`.

use crate::support;

use crate::support::{OpenPreferences, adwaita_look};
use gtk4::prelude::*;

fn drawn(widget: &gtk4::Widget, found: &mut Vec<gtk4::Widget>) {
    if widget.has_css_class("row-diagram") {
        found.push(widget.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        drawn(&current, found);
        child = current.next_sibling();
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn mouse_rows_show_their_pictures_in_libadwaita() {
    if !support::libadwaita_or_unrun("mouse_rows_show_their_pictures_in_libadwaita") {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = OpenPreferences::builder(adwaita_look())
            .id("AdwMouseDiagrams")
            .locale("en")
            .model(|model| model.active_tab = tessera_ui::SectionId::Mouse)
            .size(1120, 780)
            .open();
        let window = open.window.clone();
        support::settle_for(60, std::time::Duration::from_millis(10));
        let page = open.page(tessera_ui::SectionId::Mouse);
        let mut found = Vec::new();
        drawn(&page, &mut found);
        assert!(
            found.len() >= 4,
            "the Mouse page has its four pictures, found {}",
            found.len()
        );
        let unseen: Vec<String> = found
            .iter()
            .filter(|w| !(w.is_mapped() && w.width() > 0 && w.height() > 0))
            .map(|w| {
                format!(
                    "visible={} mapped={} {}x{} parent visible={} {}x{}",
                    w.is_visible(),
                    w.is_mapped(),
                    w.width(),
                    w.height(),
                    w.parent().is_some_and(|p| p.is_visible()),
                    w.parent().map_or(0, |p| p.width()),
                    w.parent().map_or(0, |p| p.height())
                )
            })
            .collect();
        assert!(unseen.is_empty(), "pictures not on screen: {unseen:?}");
        window.destroy();
    });
}
