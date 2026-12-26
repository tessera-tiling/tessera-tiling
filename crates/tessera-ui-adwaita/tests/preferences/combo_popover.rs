// SPDX-License-Identifier: GPL-3.0-or-later
//! An open dropdown in libadwaita stays inside its row and pads its items, as the native menu
//! of the prototype does (`.menu button { padding: 6px 10px }`): the popover ends at the
//! dropdown's right edge, never past it toward the window edge, every item shows its whole
//! text, and the items keep the menu's padding.
//!
//! Needs a display:
//! the `x11` live session runs `cargo nextest run -p tessera-ui-adwaita --test preferences combo_popover`.

use crate::support;

use crate::support::{OpenPreferences, adwaita_look};
use gtk4::prelude::*;

/// The prototype's inline padding of a menu item, in pixels.
const ITEM_PAD_INLINE: f32 = 10.0;

fn all<T: IsA<gtk4::Widget>>(widget: &gtk4::Widget, found: &mut Vec<T>) {
    if let Some(hit) = widget.downcast_ref::<T>() {
        found.push(hit.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        all(&current, found);
        child = current.next_sibling();
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_open_dropdown_stays_in_its_row_and_pads_its_whole_items() {
    if !support::libadwaita_or_unrun("an_open_dropdown_stays_in_its_row_and_pads_its_whole_items") {
        return;
    }
    crate::support::synced(|| {
        let open = OpenPreferences::builder(adwaita_look())
            .id("AdwComboPopover")
            .locale("en")
            .model(|model| model.active_tab = tessera_ui::SectionId::Application)
            .size(1120, 780)
            .open();
        let window = open.window.clone();
        let page = open.page(tessera_ui::SectionId::Application);
        assert!(
            support::wait_until(|| window.width() >= 1000),
            "the window reaches the wide form, {} px",
            window.width()
        );
        support::settle_for(20, std::time::Duration::from_millis(10));
        let mut widgets = Vec::new();
        all::<gtk4::Widget>(&page, &mut widgets);
        let rows: Vec<gtk4::Widget> = widgets
            .into_iter()
            .filter(|widget| widget.type_().name() == "AdwComboRow" && widget.is_mapped())
            .collect();
        assert!(rows.len() >= 2, "the Application page shows its dropdowns");
        let (window_x, _) = window.native().expect("a window").surface_transform();
        let mut faults = Vec::new();
        for row in &rows {
            let title = row.property::<String>("title");
            row.activate();
            let mut popovers = Vec::new();
            all::<gtk4::Popover>(row, &mut popovers);
            let popover = popovers
                .first()
                .expect("a dropdown row holds a popover")
                .clone();
            assert!(
                support::wait_until(|| popover.is_mapped() && popover.width() > 0),
                "the dropdown of '{title}' opens"
            );
            support::settle_for(10, std::time::Duration::from_millis(10));
            let popup = popover
                .surface()
                .and_then(|surface| surface.downcast::<gtk4::gdk::Popup>().ok())
                .expect("an open popover is a popup surface");
            let (popover_x, _) = popover.native().expect("a popover").surface_transform();
            let popover_end = f64::from(popup.position_x() + popup.width()) - popover_x;
            let bounds = row
                .compute_bounds(&window)
                .expect("the row is in the window");
            let row_end = window_x + f64::from(bounds.x() + bounds.width());
            if popover_end > row_end + 1.0 {
                faults.push(format!(
                    "'{title}': the popover ends at {popover_end} px, past its row at {row_end} px"
                ));
            }
            let mut labels = Vec::new();
            all::<gtk4::Label>(popover.upcast_ref(), &mut labels);
            for label in labels.iter().filter(|label| label.is_mapped()) {
                if label.layout().is_ellipsized() {
                    faults.push(format!("'{title}': '{}' is cut off", label.text()));
                }
                // A widget's bounds start inside its padding, so the inset is taken from the list.
                let list = label
                    .ancestor(gtk4::ListView::static_type())
                    .expect("a popover item is in a list view");
                let inset = label.compute_bounds(&list).map_or(0.0, |b| b.x());
                if inset < ITEM_PAD_INLINE {
                    faults.push(format!(
                        "'{title}': '{}' sits {inset} px from its item's edge",
                        label.text()
                    ));
                }
            }
            popover.popdown();
            assert!(
                support::wait_until(|| !popover.is_mapped()),
                "the dropdown of '{title}' closes"
            );
        }
        window.destroy();
        assert!(faults.is_empty(), "open dropdowns: {faults:?}");
    });
}
