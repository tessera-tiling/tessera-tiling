// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! On every swept Layouts page (each width, light and dark), the sizes are number fields: the
//! centered width, the minimum column width and the resize step show a box with no slider.

use tessera_ui::Platform;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui_adwaita::profile::AdwProfile;
use tessera_ui_test_support::conformance::sweep;

#[test]
fn every_swept_layouts_page_draws_its_sizes_as_number_fields() {
    let mut swept = 0;
    for page in
        sweep::<AdwProfile>(Platform::Linux).filter(|page| page.section == SectionId::Layouts)
    {
        let place = format!("{} px ({:?})", page.viewport.size.width, page.scheme);
        for key in [
            "layouts.centered-max-width",
            "layouts.adaptive-min-column",
            "layouts.resize-interval",
        ] {
            let number = page
                .tree
                .nodes()
                .find(|node| node.kind == NodeKind::Number && node.id.key("row") == Some(key))
                .unwrap_or_else(|| panic!("{place}: {key} is a number"));
            assert!(number.box_only, "{place}: {key} shows its box alone");
            // The resize step is the plain spin button of its row, never a spin row that repeats
            // its title.
            let plain = key == "layouts.resize-interval";
            assert_eq!(
                AdwProfile::role_at(&RoleSite::of_tree(number, Some(NodeKind::ListRow))),
                Some(if plain { "GtkSpinButton" } else { "AdwSpinRow" }),
                "{place}: {key}"
            );
        }
        swept += 1;
    }
    assert!(swept >= 4, "the sweep holds each width in light and dark");
}
