// SPDX-License-Identifier: GPL-3.0-or-later
//! Spacing page text: the description it declares follows whether the session offers title
//! bars, and the margin row kept off says what it keeps.

use tessera_ui::SectionId;
use tessera_ui::preferences::edit::{ControlId, MARGIN_STORED_ID};
use tessera_ui::preferences::sections::page_description_id;
use tessera_ui::preferences::{DecorationsSupport, PreferencesModel};
use tessera_ui::view_model::{PreferencesDraft, UiModel};

fn model(decorations: DecorationsSupport, margins: bool) -> UiModel {
    let mut model = UiModel::for_locale("pt-BR");
    model.preferences.general.decorations_support = decorations;
    model.preferences.general.window_margins = margins;
    model.preferences.general.window_margin_size = 10;
    model
}

fn description(preferences: &PreferencesModel) -> tessera_i18n::Message {
    page_description_id(SectionId::Spacing, preferences)
}

#[test]
fn the_description_names_title_bars_only_where_they_are_offered() {
    let offered = DecorationsSupport::Supported {
        refusals: Vec::new(),
    };
    let with = model(offered, true);
    let description_id = description(&with.preferences);
    assert_eq!(description_id, tessera_i18n::ids::UI_HEADER_DESC_SPACING);
    assert_ne!(
        description_id.text(&with.localizer()),
        description_id.as_str()
    );

    let without = model(DecorationsSupport::Unsupported, true);
    assert_eq!(
        description(&without.preferences),
        tessera_i18n::ids::UI_HEADER_DESC_SPACING_NO_TITLE_BARS,
        "a session that cannot hide title bars does not promise them"
    );
}

#[test]
fn the_margin_row_kept_off_declares_the_stored_hint() {
    let off = model(DecorationsSupport::Unsupported, false);
    let controls = PreferencesDraft::from_model(off).section_controls(SectionId::Spacing);
    let size = controls
        .iter()
        .find(|control| control.id == ControlId::TilingGap.id())
        .expect("the margin size is on the Spacing page");
    assert!(!size.enabled);
    assert_eq!(size.description_id, Some(MARGIN_STORED_ID));
}
