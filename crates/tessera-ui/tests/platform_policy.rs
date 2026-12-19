// SPDX-License-Identifier: GPL-3.0-or-later
//! The wording the session terms select is testable on every host.

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{build_search_index, show_icon_ids_on};
use tessera_ui::preferences::{
    LengthUnit, ReservedArea, SessionTerms, StatusIconPlace, SystemNotices, length_unit_message_on,
};
use tessera_ui::view_model::{UiModel, usable_area_tooltip_id_on};

/// The terms of a session with a menu bar and a dock.
const MENU_BAR: SessionTerms = SessionTerms {
    length_unit: LengthUnit::Points,
    status_icon: StatusIconPlace::MenuBar,
    system_notices: SystemNotices::NotificationCenter,
    reserved_area: ReservedArea::MenuBarAndDock,
    modifier_names: tessera_ui::preferences::ModifierNames::Glyphs,
};

/// The terms of a session with a taskbar and toasts.
const TASKBAR: SessionTerms = SessionTerms {
    length_unit: LengthUnit::Pixels,
    status_icon: StatusIconPlace::Tray,
    system_notices: SystemNotices::ToastArea,
    reserved_area: ReservedArea::Taskbar,
    modifier_names: tessera_ui::preferences::ModifierNames::Win,
};

/// The label the search shows for the icon switch when the model carries `terms`.
fn icon_search_label(terms: SessionTerms) -> String {
    let localizer = Localizer::with_locale("en");
    let mut model = UiModel::for_locale("en").preferences;
    model.general.terms = terms;
    build_search_index(&localizer)
        .offered(&model)
        .entries()
        .iter()
        .find(|entry| entry.anchor == "application.show-tray-icon")
        .map(|entry| entry.label.clone())
        .expect("the icon switch is searchable")
}

#[test]
fn menu_bar_terms_name_points_the_menu_bar_and_its_own_usable_area() {
    let localizer = Localizer::with_locale("en");
    assert_eq!(
        length_unit_message_on(MENU_BAR),
        tessera_i18n::ids::UI_UNIT_POINTS
    );
    assert_eq!(
        show_icon_ids_on(MENU_BAR),
        (
            tessera_i18n::ids::UI_LABEL_SHOW_MENUBAR_ICON,
            tessera_i18n::ids::UI_TOOLTIP_SHOW_MENUBAR_ICON
        )
    );
    assert_eq!(
        icon_search_label(MENU_BAR),
        localizer.text("ui-label-show-menubar-icon")
    );
    assert_eq!(
        usable_area_tooltip_id_on(MENU_BAR),
        tessera_i18n::ids::UI_TOOLTIP_IGNORE_MENU_BAR_MACOS
    );
}

#[test]
fn every_other_session_names_pixels_and_the_tray() {
    let localizer = Localizer::with_locale("en");
    for (terms, tooltip) in [
        (
            SessionTerms::default(),
            tessera_i18n::ids::UI_TOOLTIP_IGNORE_MENU_BAR,
        ),
        (TASKBAR, tessera_i18n::ids::UI_TOOLTIP_IGNORE_TASKBAR),
    ] {
        assert_eq!(
            length_unit_message_on(terms),
            tessera_i18n::ids::UI_UNIT_PIXELS,
            "{terms:?}"
        );
        assert_eq!(
            show_icon_ids_on(terms),
            (
                tessera_i18n::ids::UI_LABEL_SHOW_TRAY_ICON,
                tessera_i18n::ids::UI_TOOLTIP_SHOW_TRAY_ICON
            ),
            "{terms:?}"
        );
        assert_eq!(
            icon_search_label(terms),
            localizer.text("ui-search-entry-tray-icon"),
            "{terms:?}"
        );
        assert_eq!(usable_area_tooltip_id_on(terms), tooltip, "{terms:?}");
    }
}
