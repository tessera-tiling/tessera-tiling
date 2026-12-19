// SPDX-License-Identifier: GPL-3.0-or-later
//! "Between windows": while the margins are off the size stays disabled and says what it
//! keeps (the catalog id with the size and the unit as arguments), and the
//! smart margins wait for the margins too. Both are live again once the margins are on.

use tessera_ui::SectionId;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::view_model::{PreferencesDraft, SectionControlDescriptor, UiModel};

fn between_windows(margins: bool) -> (UiModel, Vec<SectionControlDescriptor>) {
    let mut model = UiModel::for_locale("en");
    model.preferences.general.window_margins = margins;
    model.preferences.general.window_margin_size = 10;
    let controls = PreferencesDraft::from_model(model.clone()).section_controls(SectionId::Spacing);
    (model, controls)
}

fn control<'a>(controls: &'a [SectionControlDescriptor], id: &str) -> &'a SectionControlDescriptor {
    controls
        .iter()
        .find(|control| control.id == id)
        .unwrap_or_else(|| panic!("{id} is on the Spacing page"))
}

#[test]
fn the_margin_size_and_the_smart_margins_wait_for_the_margins() {
    let (model, off) = between_windows(false);
    let size = control(&off, ControlId::TilingGap.id());
    let smart = control(&off, ControlId::SmartMargins.id());
    assert!(!size.enabled && !smart.enabled);
    assert_eq!(
        size.description,
        tessera_ui::preferences::edit::margin_stored_text(
            &model.localizer(),
            10,
            Default::default()
        ),
    );
    assert!(size.description.contains("10"), "{}", size.description);
    assert_eq!(
        size.description_id,
        Some(tessera_ui::preferences::edit::MARGIN_STORED_ID),
        "the line is the catalog id, with the value as its arguments"
    );
    assert_eq!(
        size.description_text()
            .map(|text| text.resolve(&model.localizer())),
        Some(size.description.clone()),
        "the id and its arguments word the same line the descriptor holds"
    );

    let (_, on) = between_windows(true);
    let size = control(&on, ControlId::TilingGap.id());
    let smart = control(&on, ControlId::SmartMargins.id());
    assert!(size.enabled && smart.enabled);
    assert_eq!(size.description, "", "no help while the size applies");
    assert_eq!(size.description_id, None, "no line while the size applies");
}

/// A size of 0 is still a kept value: with the margins off the line says so, as for any size.
#[test]
fn a_kept_size_of_zero_is_worded_like_any_other_while_the_margins_are_off() {
    let mut model = UiModel::for_locale("en");
    model.preferences.general.window_margins = false;
    model.preferences.general.window_margin_size = 0;
    let kept = tessera_ui::preferences::edit::margin_stored_text(
        &model.localizer(),
        0,
        Default::default(),
    );
    let controls = PreferencesDraft::from_model(model).section_controls(SectionId::Spacing);
    assert_eq!(
        control(&controls, ControlId::TilingGap.id()).description,
        kept
    );
}
