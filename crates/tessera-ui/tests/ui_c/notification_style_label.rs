// SPDX-License-Identifier: GPL-3.0-or-later
//! The label of the system notification channel names the OS that owns it (or, on Linux, the
//! desktop that shows it).

use tessera_settings::NotificationStyle;
use tessera_ui::view_model::{notification_style_message_id_on, usable_area_label_id_on};
use tessera_ui::{Desktop, Platform};

#[test]
fn the_system_channel_is_named_after_the_platform_or_the_desktop() {
    let system = NotificationStyle::System;
    for (platform, desktop, id) in [
        (
            Some(Platform::MacOs),
            None,
            tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_MACOS,
        ),
        (
            Some(Platform::Windows),
            None,
            tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_WINDOWS,
        ),
        (
            Some(Platform::Linux),
            Some(Desktop::Gnome),
            tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_GNOME,
        ),
        (
            Some(Platform::Linux),
            Some(Desktop::Plasma),
            tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_PLASMA,
        ),
        (
            Some(Platform::Linux),
            Some(Desktop::Xfce),
            tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_XFCE,
        ),
        (
            Some(Platform::Linux),
            None,
            tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM,
        ),
        (None, None, tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM),
    ] {
        assert_eq!(
            notification_style_message_id_on(
                system,
                terms(platform),
                desktop.map(Desktop::notice_style_label)
            ),
            id
        );
    }
    // The OS wins over a desktop name an odd environment carries.
    assert_eq!(
        notification_style_message_id_on(
            system,
            terms(Some(Platform::MacOs)),
            Some(Desktop::Gnome.notice_style_label())
        ),
        tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_MACOS
    );
    assert_eq!(
        notification_style_message_id_on(
            NotificationStyle::Hud,
            terms(Some(Platform::Linux)),
            Some(Desktop::Plasma.notice_style_label())
        ),
        tessera_i18n::ids::UI_NOTIFICATION_STYLE_HUD
    );
}

/// The usable-area title names the desktop that reserves the area (or Windows).
#[test]
fn the_usable_area_title_names_the_desktop() {
    let neutral_id = usable_area_label_id_on(None, terms(Some(Platform::Linux)));
    assert_eq!(neutral_id, tessera_i18n::ids::UI_LABEL_IGNORE_MENU_BAR);
    assert_eq!(
        usable_area_label_id_on(None, terms(Some(Platform::MacOs))),
        neutral_id
    );
    assert_eq!(
        usable_area_label_id_on(None, terms(Some(Platform::Windows))),
        tessera_i18n::ids::UI_LABEL_IGNORE_MENU_BAR_WINDOWS
    );
    assert_eq!(
        usable_area_label_id_on(
            Some(Desktop::Xfce.usable_area_copy()),
            terms(Some(Platform::Linux))
        ),
        tessera_i18n::ids::UI_LABEL_IGNORE_MENU_BAR_XFCE
    );
}

use tessera_ui::session_terms as terms;

/// The desktop copy follows the desktop the composition root reported; without one, the notice
/// label falls back to the session the model states, and a session that names no desktop keeps
/// the generic wording.
#[test]
fn the_desktop_copy_is_filled_from_the_reported_desktop_or_the_stated_session() {
    use tessera_ui::preferences::{PreferencesModel, SessionKind, WindowManagerId};
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.fill_desktop_copy(Desktop::named_by("KDE"));
    assert_eq!(
        model.general.usable_area_copy,
        Some(Desktop::Plasma.usable_area_copy())
    );
    assert_eq!(
        model.general.notice_style_label,
        Some(Desktop::Plasma.notice_style_label())
    );

    model.about.session = SessionKind::Desktop {
        desktop: Some(vec!["Plasma".to_owned()]),
        display: None,
    };
    model.about.window_manager = WindowManagerId::KWin;
    model.fill_desktop_copy(None);
    assert_eq!(model.general.usable_area_copy, None);
    assert_eq!(
        model.general.notice_style_label,
        Some(Desktop::Plasma.notice_style_label())
    );

    model.about.session = SessionKind::Unreported;
    model.about.window_manager = WindowManagerId::Named("xfwm4".to_owned());
    model.fill_desktop_copy(None);
    assert_eq!(model.general.usable_area_copy, None);
    assert_eq!(model.general.notice_style_label, None);
}
