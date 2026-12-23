// SPDX-License-Identifier: GPL-3.0-or-later
//! The length unit travels with the shared descriptor, so every provider can write it after
//! the field: `px` where frames are placed in screen pixels, `pt` on macOS (AX points).

use tessera_ui::preferences::length_unit_message_on;
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui::{Platform, SectionId};

const EVERY: [Option<Platform>; 4] = [
    None,
    Some(Platform::Linux),
    Some(Platform::MacOs),
    Some(Platform::Windows),
];

fn unit_of(section: SectionId, id: &str, platform: Option<Platform>) -> Option<&'static str> {
    let mut model = UiModel::for_locale("en");
    model.preferences.general.terms = terms(platform);
    PreferencesDraft::from_model(model)
        .section_controls(section)
        .into_iter()
        .find(|control| control.id == id)
        .unwrap_or_else(|| panic!("{section:?} has the control {id}"))
        .unit_message
        .map(|message| message.as_str())
}

#[test]
fn the_pixel_rows_carry_the_pixel_unit() {
    for platform in EVERY {
        let want = if platform == Some(Platform::MacOs) {
            "ui-unit-points"
        } else {
            "ui-unit-pixels"
        };
        assert_eq!(
            length_unit_message_on(terms(platform)).as_str(),
            want,
            "{platform:?}"
        );
    }
    for platform in EVERY {
        let unit = length_unit_message_on(terms(platform)).as_str();
        for (section, id) in [
            (SectionId::Spacing, "tiling.gap"),
            (SectionId::Spacing, "tiling.padding"),
            (SectionId::Layouts, "layouts.min-width"),
            (SectionId::Layouts, "layouts.min-height"),
        ] {
            assert_eq!(
                unit_of(section, id, platform),
                Some(unit),
                "{id} {platform:?}"
            );
        }
    }
}

/// The unit is written after the field, so the title does not repeat it: no language names the
/// pixel in the title of a length row.
#[test]
fn the_titles_of_the_length_rows_do_not_name_the_pixel() {
    for locale in tessera_i18n::shipped_locales() {
        for (section, id) in [
            (SectionId::Spacing, "tiling.gap"),
            (SectionId::Spacing, "tiling.padding"),
            (SectionId::Layouts, "layouts.min-width"),
            (SectionId::Layouts, "layouts.min-height"),
        ] {
            let controls =
                PreferencesDraft::from_model(UiModel::for_locale(locale)).section_controls(section);
            let title = &controls
                .iter()
                .find(|control| control.id == id)
                .unwrap_or_else(|| panic!("{section:?} has the control {id}"))
                .label;
            assert!(
                !title.to_lowercase().contains("pixel"),
                "{locale} {id}: {title}"
            );
        }
    }
}

#[test]
fn the_window_count_carries_the_windows_unit() {
    assert_eq!(
        unit_of(SectionId::Layouts, "layouts.max-count", None),
        Some("ui-unit-windows")
    );
}

#[test]
fn the_resize_step_carries_the_percent_unit() {
    assert_eq!(
        unit_of(SectionId::Layouts, "layouts.resize-interval", None),
        Some("ui-unit-percent")
    );
}

#[test]
fn a_row_without_a_unit_carries_none() {
    assert_eq!(
        unit_of(SectionId::Layouts, "layouts.overflow-policy", None),
        None
    );
}

use tessera_ui::session_terms as terms;
