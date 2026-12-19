// SPDX-License-Identifier: GPL-3.0-or-later
//! The default-settings model of the plain window tests.

/// The default-settings model every plain window test opens.
pub fn default_model() -> tessera_ui::PreferencesModel {
    tessera_ui::PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &tessera_i18n::Localizer::with_locale("en"),
    )
}

/// The sections the default model offers, in display order: the sidebar lists these, while the
/// stack holds a page for every section of `tessera_ui::SectionId::all()`.
pub fn offered_sections() -> Vec<tessera_ui::SectionId> {
    let model = default_model();
    tessera_ui::SectionId::all()
        .iter()
        .copied()
        .filter(|section| section.offered(&model))
        .collect()
}
