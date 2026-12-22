// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences window has one look on Windows: `winui`. `win32` draws the tray and the
//! HUD, so the Appearance model never lists it as a look, and a host with `auto` plus one
//! look has no look row.

#[allow(unused_imports)]
use crate::common;
use common::fixture_on;
use tessera_ui::Platform;

use tessera_app::wiring::preferences_model;
use tessera_settings::UiStyle;
use tessera_ui::view_model::UiStyleChoice;

#[rstest::rstest]
#[case::linux(Platform::Linux)]
#[case::macos(Platform::MacOs)]
#[case::windows(Platform::Windows)]
fn win32_is_never_listed_as_a_look(#[case] platform: Platform) {
    let fx = fixture_on(platform, "");
    let model = preferences_model(&fx.session);
    assert!(
        model
            .general
            .ui_styles
            .iter()
            .all(|choice| choice.style.as_str() != "win32"),
        "`win32` is a provider, not a look"
    );
}

#[test]
fn auto_plus_winui_offers_no_look_row() {
    let fx = fixture_on(Platform::Windows, "");
    let mut general = preferences_model(&fx.session).general;
    general.ui_styles = vec![
        UiStyleChoice::AUTO,
        UiStyleChoice {
            style: UiStyle::new("winui"),
            label_id: tessera_i18n::ids::UI_UI_STYLE_WINUI,
        },
    ];
    assert!(!general.ui_style_offered());
}
