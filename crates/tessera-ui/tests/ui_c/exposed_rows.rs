// SPDX-License-Identifier: GPL-3.0-or-later
//! Every preference row the contract exposes names a control that the pages describe.

use tessera_settings::NotificationStyle;
use tessera_ui::SectionId;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::view_model::{PreferencesDraft, UiStyleChoice};
use tessera_ui_test_support::conformance::preference_rows;

#[test]
fn every_exposed_row_names_a_control_the_pages_describe() {
    let mut draft = PreferencesDraft::for_locale("en");
    // The overlay rows are listed only while the channel is the HUD.
    draft.model.preferences.general.notification_style = NotificationStyle::Hud;
    // The per-monitor switch is offered only with several monitors.
    draft.model.preferences.outputs = vec!["DP-1".to_owned(), "DP-2".to_owned()];
    // The look row is offered only where there are looks to choose between.
    draft.model.preferences.general.ui_styles = vec![
        UiStyleChoice::AUTO,
        UiStyleChoice {
            style: tessera_settings::UiStyle::new("first"),
            label_id: tessera_i18n::ids::UI_UI_STYLE_AUTO,
        },
        UiStyleChoice {
            style: tessera_settings::UiStyle::new("second"),
            label_id: tessera_i18n::ids::UI_UI_STYLE_AUTO,
        },
    ];
    let ids: Vec<String> = SectionId::all()
        .iter()
        .copied()
        .flat_map(|section| draft.section_controls(section))
        .map(|control| control.id)
        .collect();
    let mut exposed = 0;
    for row in preference_rows() {
        if let Some(id) = ControlId::parse(&row.anchor).map(ControlId::id) {
            exposed += 1;
            if id == "session.scope" || id == "session.output" {
                continue;
            }
            assert!(ids.iter().any(|known| known == id), "{}: {id}", row.anchor);
        }
    }
    assert!(exposed > 8, "shortcut rows are exposed too");
}
