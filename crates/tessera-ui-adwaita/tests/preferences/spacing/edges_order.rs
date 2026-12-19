// SPDX-License-Identifier: GPL-3.0-or-later
//! In the libadwaita look the rows of the screen edges that are built again when "Adjust each
//! side" is turned on or off take the place of the rows they replace: the distance and the side
//! fields stay above the switch, not appended below it.
//!
//! Needs a display:
//! the `x11` live session runs `env TESSERA_REQUIRE_ADWAITA=1 cargo test -p tessera-ui-adwaita --test preferences_appearance_edges_order`.

use crate::support;

use std::rc::Rc;

use crate::support::{adwaita_look, find_named, section_stack, settle, wait_until};
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui_gtk_toolkit::present_preferences;

const SIDES: [&str; 4] = [
    ControlId::PaddingTop.id(),
    ControlId::PaddingRight.id(),
    ControlId::PaddingBottom.id(),
    ControlId::PaddingLeft.id(),
];

/// Where the control `name` starts on `page`: its line (`y`), then its place in the line (`x`).
/// The core tree sets the side fields two to a line, each in a list of its own, so the place on
/// the page is what orders them, not an index in one list.
fn origin(page: &gtk4::Widget, name: &str) -> (f32, f32) {
    let point = find_named(page, name)
        .unwrap_or_else(|| panic!("the page has {name}"))
        .compute_point(page, &gtk4::graphene::Point::zero())
        .unwrap_or_else(|| panic!("{name} is on the page"));
    (point.y(), point.x())
}

/// Whether `next` is read after `first`: on a later line, or further along the same line.
fn after(first: (f32, f32), next: (f32, f32)) -> bool {
    next.0 > first.0 + 0.5 || ((next.0 - first.0).abs() <= 0.5 && next.1 > first.1)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn rebuilt_edge_rows_stay_above_the_sides_switch_in_libadwaita() {
    if !support::libadwaita_or_unrun("rebuilt_edge_rows_stay_above_the_sides_switch_in_libadwaita")
    {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.adwEdgesOrder");
        let model =
            PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer());
        let window = present_preferences(&app, adwaita_look().as_ref(), &model, Rc::new(|_| {}));
        window.present();
        let stack = section_stack(window.upcast_ref());
        stack.set_visible_child_name("spacing");
        assert!(wait_until(|| window.is_active() && stack.is_mapped()));
        settle();
        let page = stack.child_by_name("spacing").expect("the appearance page");
        let switch = find_named(&page, &super::sides_row()).expect("the sides switch");

        for on in [true, false, true, false] {
            switch.set_property("active", on);
            settle();
            let switch = origin(&page, &super::sides_row());
            if on {
                // Rebuilt rows share one origin until GTK allocates them; a loaded run is slower.
                wait_until(|| {
                    let sides = SIDES.map(|name| origin(&page, name));
                    sides.windows(2).all(|pair| pair[0] != pair[1])
                });
                let switch = origin(&page, &super::sides_row());
                let sides = SIDES.map(|name| origin(&page, name));
                assert!(
                    sides.windows(2).all(|pair| after(pair[0], pair[1])) && after(sides[3], switch),
                    "sides on: the side rows {sides:?} are in order above the switch ({switch:?})"
                );
            } else {
                let distance = origin(&page, ControlId::TilingPadding.id());
                assert!(
                    after(distance, switch),
                    "sides off: the distance ({distance:?}) is above the switch ({switch:?})"
                );
            }
        }
        window.destroy();
    });
}
