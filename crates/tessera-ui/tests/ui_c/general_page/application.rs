// SPDX-License-Identifier: GPL-3.0-or-later
//! The Application page: the look it offers, how Tessera starts, the icon switch, the
//! notices and the radio rows that explain their options (the notification channel and
//! the agent mode).

use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::navigation::show_icon_ids_on;
use tessera_ui::view_model::{PreferencesDraft, UiModel, UiStyleChoice};
use tessera_ui::{Platform, SectionId};

use super::{controls, find, section_after, two_looks};

/// A host with fewer than two providers has nothing to choose: the row is left out.
#[test]
fn a_host_with_one_look_has_no_look_row() {
    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    draft.model.preferences.general.ui_styles = vec![UiStyleChoice::AUTO];
    let ids: Vec<String> = draft
        .section_controls(SectionId::Application)
        .into_iter()
        .map(|control| control.id)
        .collect();
    assert!(
        !ids.iter().any(|id| id == "application.ui-style"),
        "{ids:?}"
    );
    draft.model.preferences.general.ui_styles = two_looks();
    let ids: Vec<String> = draft
        .section_controls(SectionId::Application)
        .into_iter()
        .map(|control| control.id)
        .collect();
    assert!(ids.iter().any(|id| id == "application.ui-style"), "{ids:?}");
}

/// The notice time is only offered while the overlay is the notification channel.
#[test]
fn the_duration_row_shows_only_with_the_overlay() {
    let ids =
        |section| -> Vec<String> { controls(section).into_iter().map(|(_, id)| id).collect() };
    assert!(ids(SectionId::Application).contains(&"application.hud-duration".to_owned()));

    let mut draft = PreferencesDraft::for_locale("en");

    draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    draft.model.preferences.general.notification_style =
        tessera_settings::NotificationStyle::System;
    let without: Vec<String> = draft
        .section_controls(SectionId::Application)
        .into_iter()
        .map(|control| control.id)
        .collect();
    assert!(!without.contains(&"application.hud-duration".to_owned()));
}

/// The radio rows name every option and explain it, in the order the choice
/// control reports the selection in.
#[test]
fn the_radio_options_carry_their_explanations() {
    use tessera_ui::view_model::ControlKind;

    for (section, id, expected) in [(
        SectionId::Application,
        "application.notification-style",
        &[
            (
                tessera_ui::view_model::notification_style_message_id_on(
                    tessera_settings::NotificationStyle::Hud,
                    Default::default(),
                    None,
                ),
                tessera_i18n::ids::UI_NOTIFICATION_STYLE_OVERLAY_HELP,
            ),
            (
                tessera_ui::view_model::notification_style_message_id_on(
                    tessera_settings::NotificationStyle::System,
                    Default::default(),
                    None,
                ),
                tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_HELP,
            ),
        ][..],
    )] {
        for locale in shipped_locales() {
            let controls = section_after(locale, section, |general| {
                general.notification_style = tessera_settings::NotificationStyle::Hud;
            });
            let control = find(&controls, id).unwrap_or_else(|| panic!("{locale}: no {id}"));
            assert_eq!(
                control.kind,
                ControlKind::Radio,
                "{locale} {id} picks from options in view"
            );
            let options: Vec<(tessera_i18n::Message, tessera_i18n::Message)> = control
                .options
                .iter()
                .map(|option| (option.label_id, option.description_id.expect("explained")))
                .collect();
            assert_eq!(options, expected, "{locale} {id} explains each option");
            if id == "application.notification-style" {
                assert_eq!(
                    control.description_id, None,
                    "{locale}: the options explain themselves, the row says nothing"
                );
                assert!(control.description.is_empty(), "{locale}");
            }
            for option in &control.options {
                assert!(
                    !option.label.trim().is_empty() && !option.description.trim().is_empty(),
                    "{locale} {id} words and explains {}",
                    option.label_id.as_str()
                );
            }
        }
    }
}

/// The organization switch is a neutral row: its value is the state of the
/// session, and flipping it asks for `SetTilingEnabled`, never a saved key by
/// another name.
#[test]
fn the_organization_switch_follows_the_session_and_asks_for_the_change() {
    use tessera_ui::preferences::PreferencesChange;
    use tessera_ui::preferences::edit::{ControlId, Edit, change_for};

    let mut draft = PreferencesDraft::for_locale("en");

    draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    draft.model.preferences.tiling_enabled = true;
    let switch = draft
        .section_controls(SectionId::Application)
        .into_iter()
        .find(|control| control.id == "application.tiling")
        .expect("the Application page carries the organization switch");
    assert_eq!(switch.value, "true");
    assert_eq!(
        ControlId::parse("application.tiling"),
        Some(ControlId::Tiling)
    );

    let localizer = Localizer::with_locale("en");
    assert_eq!(
        change_for(
            "application.tiling",
            Edit::Toggle(false),
            &draft.model.preferences,
            &localizer
        ),
        Some(Ok(PreferencesChange::SetTilingEnabled(false)))
    );
}

/// A disabled "Start at login" switch says why (its reason), not what it does.
#[test]
fn the_disabled_autostart_switch_carries_the_reason() {
    use tessera_ui::autostart::{AutostartError, AutostartState};
    let localizer = Localizer::with_locale("en");
    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    draft.model.preferences.application.autostart = AutostartState::Unavailable {
        reason: AutostartError::ApprovalRequired,
    };
    let control = draft
        .section_controls(SectionId::Application)
        .into_iter()
        .find(|control| control.id == "application.autostart")
        .expect("the autostart control");
    assert!(!control.enabled);
    assert_eq!(
        control.description,
        localizer.text("error-app-autostart-requires-approval")
    );
    assert_ne!(control.description, localizer.text("ui-tooltip-autostart"));
}

/// "Start at login" is on in a model nobody changed, and turning it off asks for the change.
#[test]
fn the_autostart_switch_is_on_by_default_and_turns_off() {
    use tessera_ui::preferences::edit::{Edit, change_for};
    let localizer = Localizer::with_locale("en");
    let draft = PreferencesDraft::for_locale("en");
    let control = draft
        .section_controls(SectionId::Application)
        .into_iter()
        .find(|control| control.id == "application.autostart")
        .expect("the autostart control");
    assert_eq!(control.value, "true");
    assert!(control.enabled);
    assert_eq!(
        change_for(
            "application.autostart",
            Edit::Toggle(false),
            &draft.model.preferences,
            &localizer
        ),
        Some(Ok(tessera_ui::PreferencesChange::SetAutostart(false)))
    );
}

/// GTK hides the overlay options while the channel is the system notification;
/// the neutral page does the same instead of listing them disabled.
#[test]
fn the_hud_rows_leave_the_page_when_the_channel_is_the_system_notification() {
    let ids = |style| {
        let mut draft = PreferencesDraft::for_locale("en");
        draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        draft.model.preferences.general.notification_style = style;
        draft
            .section_controls(SectionId::Application)
            .into_iter()
            .map(|control| control.id)
            .collect::<Vec<_>>()
    };
    let hud_rows = [
        "application.layout-hud",
        "application.layout-hud-space",
        "application.window-count-hud",
    ];
    let system = ids(tessera_settings::NotificationStyle::System);
    let overlay = ids(tessera_settings::NotificationStyle::Hud);
    for id in hud_rows {
        assert!(!system.iter().any(|found| found == id), "{id} shown");
        assert!(overlay.iter().any(|found| found == id), "{id} missing");
    }
    assert!(
        system
            .iter()
            .any(|id| id == "application.notification-style")
    );
}

/// On macOS the icon lives in the menu bar: the switch exists in every catalog and the page
/// shows the catalog's help; the tray wording stays for the other platforms.
#[test]
fn the_icon_switch_speaks_of_the_menu_bar_on_macos() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for id in ["ui-label-show-menubar-icon", "ui-tooltip-show-menubar-icon"] {
            assert_ne!(localizer.text(id), id, "{locale} lacks {id}");
        }
    }
    assert_eq!(
        show_icon_ids_on(terms(Some(Platform::MacOs))),
        (
            tessera_i18n::ids::UI_LABEL_SHOW_MENUBAR_ICON,
            tessera_i18n::ids::UI_TOOLTIP_SHOW_MENUBAR_ICON
        )
    );
    for platform in [None, Some(Platform::Linux), Some(Platform::Windows)] {
        assert_eq!(
            show_icon_ids_on(terms(platform)),
            (
                tessera_i18n::ids::UI_LABEL_SHOW_TRAY_ICON,
                tessera_i18n::ids::UI_TOOLTIP_SHOW_TRAY_ICON
            ),
            "{platform:?}"
        );
    }
    let localizer = Localizer::with_locale("en");
    for platform in [
        None,
        Some(Platform::Linux),
        Some(Platform::MacOs),
        Some(Platform::Windows),
    ] {
        let (label_id, tooltip_id) = show_icon_ids_on(terms(platform));
        let mut model = UiModel::for_locale("en");
        model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        model.preferences.general.terms = terms(platform);
        let control = PreferencesDraft::from_model(model)
            .section_controls(SectionId::Application)
            .into_iter()
            .find(|control| control.id == "application.show-tray-icon")
            .expect("the icon switch");
        assert_eq!(control.label, label_id.text(&localizer), "{platform:?}");
        assert_eq!(
            control.description,
            tooltip_id.text(&localizer),
            "{platform:?}"
        );
    }
}

use tessera_ui::session_terms as terms;

/// Only the supplied label decides the name of the system channel.
#[test]
fn the_notice_capability_names_the_system_channel() {
    use tessera_ui::Desktop;
    use tessera_ui::preferences::{SessionKind, WindowManagerId};

    let mut model = UiModel::for_locale("en");

    model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.preferences.general.notice_style_label = Some(Desktop::Xfce.notice_style_label());
    model.preferences.about.session = SessionKind::desktop(Some("GNOME"), None);
    model.preferences.about.window_manager = WindowManagerId::GnomeShell;

    let control = PreferencesDraft::from_model(model)
        .section_controls(SectionId::Application)
        .into_iter()
        .find(|control| control.id == "application.notification-style")
        .expect("notification-style control");
    assert_eq!(
        control.options[1].label_id,
        tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_XFCE
    );
}

/// The Application page holds the notices, the startup-and-tray group and the test action.
#[test]
fn application_holds_notifications_startup_and_tray() {
    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    draft.model.preferences.general.notification_style = tessera_settings::NotificationStyle::Hud;
    let controls = draft.section_controls(SectionId::Application);
    let group_of = |id: &str| {
        find(&controls, id)
            .unwrap_or_else(|| panic!("{id} is on the Application page"))
            .group
            .as_ref()
            .map(|group| group.id)
    };
    assert_eq!(
        group_of("application.notification-style"),
        Some(tessera_i18n::ids::UI_SECTION_APPLICATION_NOTIFICATIONS)
    );
    for id in [
        "application.layout-hud",
        "application.layout-hud-space",
        "application.window-count-hud",
        "application.hud-duration",
        "application.test-notification",
    ] {
        assert_eq!(
            group_of(id),
            Some(tessera_i18n::ids::UI_SECTION_APPLICATION_NOTIFICATIONS),
            "{id}"
        );
    }
    for id in ["application.autostart", "application.show-tray-icon"] {
        assert_eq!(
            group_of(id),
            Some(tessera_i18n::ids::UI_SECTION_APPLICATION_STARTUP_TRAY),
            "{id}"
        );
    }
}

/// The overlay values stay saved while the system channel hides their rows.
#[test]
fn their_saved_values_survive_changing_the_channel() {
    use tessera_ui::preferences::{
        PreferencesChange, PreferencesModel,
        capture::keep,
        edit::{Edit, change_for},
    };

    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.general.notification_style = tessera_settings::NotificationStyle::Hud;
    model.general.hud.duration_ms = 1234;
    model.general.hud.enables_layout_hud = false;
    model.general.hud.enables_layout_hud_on_space_change = false;
    model.general.hud.enables_window_count_hud = false;
    model.general.hide_menu_bar_icon = true;
    let send = |model: &mut PreferencesModel, index: usize| {
        let change = change_for(
            "application.notification-style",
            Edit::Choice(index),
            model,
            &localizer,
        )
        .expect("the channel is a choice")
        .expect("a listed channel applies");
        assert!(matches!(change, PreferencesChange::SetNotificationStyle(_)));
        keep(model, &change);
    };
    send(&mut model, 1);
    assert_eq!(
        model.general.notification_style,
        tessera_settings::NotificationStyle::System
    );
    assert_eq!(model.general.hud.duration_ms, 1234);
    assert!(!model.general.hud.enables_layout_hud);
    assert!(!model.general.hud.enables_layout_hud_on_space_change);
    assert!(!model.general.hud.enables_window_count_hud);
    assert!(model.general.hide_menu_bar_icon);
    let draft = PreferencesDraft::from_model(UiModel {
        preferences: model.clone(),
        ..UiModel::for_locale("en")
    });
    let draft_controls = draft.section_controls(SectionId::Application);
    let ids: Vec<&str> = draft_controls
        .iter()
        .map(|control| control.id.as_str())
        .collect();
    assert!(!ids.contains(&"application.hud-duration"));
    assert!(ids.contains(&"application.test-notification"));
    send(&mut model, 0);
    assert_eq!(
        model.general.notification_style,
        tessera_settings::NotificationStyle::Hud
    );
    assert_eq!(model.general.hud.duration_ms, 1234);
    let back = PreferencesDraft::from_model(UiModel {
        preferences: model,
        ..UiModel::for_locale("en")
    });
    let back_controls = back.section_controls(SectionId::Application);
    let hud = find(&back_controls, "application.hud-duration")
        .expect("the duration row is back with the overlay channel");
    assert_eq!(hud.value, "1234");
}

/// The autostart switch and the tray switch go through the same shared edit path.
#[test]
fn autostart_changes_through_the_same_provider_as_the_tray() {
    use tessera_ui::preferences::{
        PreferencesChange, PreferencesModel,
        capture::keep,
        edit::{Edit, change_for},
    };

    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    for (id, edit, expected) in [
        (
            "application.autostart",
            Edit::Toggle(true),
            PreferencesChange::SetAutostart(true),
        ),
        (
            "application.show-tray-icon",
            Edit::Toggle(false),
            PreferencesChange::SetHideMenuBarIcon(true),
        ),
    ] {
        assert_eq!(
            change_for(id, edit, &model, &localizer),
            Some(Ok(expected)),
            "{id}"
        );
    }
    let mut model = model;
    keep(&mut model, &PreferencesChange::SetAutostart(true));
    assert!(matches!(
        model.application.autostart,
        tessera_ui::autostart::AutostartState::Enabled
    ));
    keep(&mut model, &PreferencesChange::SetHideMenuBarIcon(true));
    assert!(model.general.hide_menu_bar_icon);
}

#[test]
fn new_version_status_and_consent_are_independent() {
    use tessera_ui::preferences::VersionAnswer::*;
    let mut draft = PreferencesDraft::for_locale("en");
    for (answer, text) in [
        (None, "Not checked"),
        (Reading, "Checking"),
        (Newest, "latest version"),
        (Failed, "Could not read"),
    ] {
        draft.model.preferences.general.updates.answer = answer;
        let rows = draft.section_controls(SectionId::Application);
        let index = rows
            .iter()
            .position(|r| r.id == "application.check-new-version")
            .unwrap();
        assert_eq!(rows[index - 1].id, "application.notify-new-version");
        assert_eq!(rows[index + 1].id, "application.notification-style");
        assert_eq!(rows[index].enabled, answer != Reading);
        assert!(rows[index].description.contains(text));
    }
    let general = &mut draft.model.preferences.general;
    general.updates.available = Some("9.0.0".into());
    let rows = draft.section_controls(SectionId::Application);
    assert!(rows.iter().any(|r| r.description.contains("9.0.0")));
    for key in [
        "application.check-new-version",
        "application.notify-new-version",
    ] {
        draft
            .model
            .preferences
            .general
            .unavailable
            .insert(key.into(), "Flatpak".into());
    }
    assert!(
        !draft
            .section_controls(SectionId::Application)
            .iter()
            .any(|r| r.id.ends_with("new-version"))
    );
    let hidden = tessera_ui::preferences::hidden_controls(
        &draft.model.preferences,
        &draft.model.localizer(),
    );
    assert_eq!(
        hidden
            .iter()
            .filter(|h| h.title == "Updates" && h.reason == "Flatpak")
            .count(),
        1
    );
}
