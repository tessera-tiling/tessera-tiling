// SPDX-License-Identifier: GPL-3.0-or-later
//! A dropdown row in libadwaita is as wide as the value it shows, as in the prototype: the value
//! takes the width of its own text, and no blank space sits before a short value.
//!
//! Needs a display:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences combo_value_width`.

use crate::support;

use crate::support::{OpenPreferences, adwaita_look};
use gtk4::prelude::*;

/// The labels that show the current value of a combo row: in the row's own list view, never in
/// its pop-up.
fn values(widget: &gtk4::Widget, in_combo: bool, in_view: bool, found: &mut Vec<gtk4::Label>) {
    if widget.is::<gtk4::Popover>() {
        return;
    }
    let in_combo = in_combo || widget.type_().name() == "AdwComboRow";
    let in_view = in_view || (in_combo && widget.is::<gtk4::ListView>());
    if in_view && let Some(label) = widget.downcast_ref::<gtk4::Label>() {
        found.push(label.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        values(&current, in_combo, in_view, found);
        child = current.next_sibling();
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_dropdown_value_is_as_wide_as_its_text() {
    if !support::libadwaita_or_unrun("a_dropdown_value_is_as_wide_as_its_text") {
        return;
    }
    crate::support::synced(|| {
        let open = OpenPreferences::builder(adwaita_look())
            .id("AdwComboValueWidth")
            .locale("en")
            .model(|model| model.active_tab = tessera_ui::SectionId::Application)
            .size(1120, 780)
            .open();
        let window = open.window.clone();
        let page = open.page(tessera_ui::SectionId::Application);
        let shown = || {
            let mut found = Vec::new();
            values(&page, false, false, &mut found);
            found.retain(|label| label.is_mapped());
            found
        };
        assert!(
            support::wait_until(
                || window.width() >= 1000 && shown().iter().all(|label| !label.hexpands())
            ),
            "the window reaches the wide form, {} px",
            window.width()
        );
        support::settle_for(20, std::time::Duration::from_millis(10));
        let shown = shown();
        assert!(
            shown.len() >= 2,
            "the Application page shows its dropdown values, found {}",
            shown.len()
        );
        let wide: Vec<String> = shown
            .iter()
            .filter_map(|label| {
                let text = label
                    .create_pango_layout(Some(&label.text()))
                    .pixel_size()
                    .0;
                (label.width() > text + 1).then(|| {
                    format!(
                        "'{}' takes {} px for {text} px of text",
                        label.text(),
                        label.width()
                    )
                })
            })
            .collect();
        assert!(
            wide.is_empty(),
            "dropdown values wider than their text: {wide:?}"
        );
        window.destroy();
    });
}
