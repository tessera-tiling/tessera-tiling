// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract: the Mac preview model carries the session terms the app gives a Mac session (the
//! platform-to-terms mapping lives in `tessera-app`).

use tessera_ui::preferences::{
    LengthUnit, ReservedArea, SessionTerms, StatusIconPlace, SystemNotices,
};

#[test]
fn the_mac_preview_model_speaks_the_mac_terms() {
    let localizer = tessera_i18n::Localizer::with_locale("pt-BR");
    let model =
        tessera_ui_test_support::test_support::mac_preferences::macos_preferences_model(&localizer);
    assert_eq!(
        model.general.terms,
        SessionTerms {
            length_unit: LengthUnit::Points,
            status_icon: StatusIconPlace::MenuBar,
            system_notices: SystemNotices::NotificationCenter,
            reserved_area: ReservedArea::MenuBarAndDock,
            modifier_names: tessera_ui::preferences::ModifierNames::Glyphs,
        }
    );
}

#[test]
fn the_mac_preview_model_is_drawn_in_the_mac_design() {
    use tessera_ui::Design;
    use tessera_ui::toolkit::drawn::DrawnValues;
    let localizer = tessera_i18n::Localizer::with_locale("pt-BR");
    let model =
        tessera_ui_test_support::test_support::mac_preferences::macos_preferences_model(&localizer);
    assert_eq!(model.drawn, DrawnValues::for_design(Design::MacOs));
}
