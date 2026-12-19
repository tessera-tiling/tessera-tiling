// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray model names the place the layout in force belongs to.
//!
//! The menu says "Layout in <place>": the workspace the session is
//! on when the backend enumerates workspaces, the focused monitor otherwise.

#[allow(unused_imports)]
use crate::ui_and_parity::common;

use tessera_app::wiring::tray_model;
use tessera_i18n::Localizer;
use tessera_ui::tray::TrayLayoutPlace;

const CONFIG: &str = "layouts:\n  - tall\n  - wide\n";

#[test]
fn the_tray_model_names_the_workspace_in_force() {
    let fx = common::fixture(CONFIG);
    let model = tray_model(&fx.session);

    assert_eq!(
        model.layout_place,
        Some(TrayLayoutPlace::Workspace {
            index: 0,
            name: Some("1".into()),
        }),
        "the fake backend enumerates workspaces"
    );

    // The menu draws the place in the user's language.
    let localizer = Localizer::with_locale("en");
    let menu = tessera_ui::toolkit::tray::tray_items(
        &tessera_ui::toolkit::tray::tray_menu(&model),
        &localizer,
    );
    let layout = menu
        .iter()
        .find(|item| item.is_submenu() && item.is_exclusive())
        .expect("the menu has a layout submenu");
    assert_eq!(
        layout.label,
        localizer.text_with_pairs("ui-tray-layout-in", &[("where", "1".into())])
    );
}
