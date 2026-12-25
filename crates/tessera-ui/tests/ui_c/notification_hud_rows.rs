// SPDX-License-Identifier: GPL-3.0-or-later
//! The Application page's notification-permission and HUD-support rows

use tessera_ui::SectionId;
use tessera_ui::notification::NotificationAccess;
use tessera_ui::view_model::{PreferencesDraft, SectionControlDescriptor};

fn application(access: NotificationAccess, space_supported: bool) -> Vec<SectionControlDescriptor> {
    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences.general.notification_access = access;
    // The HUD rows are listed only on the overlay channel.
    draft.model.preferences.general.notification_style = tessera_settings::NotificationStyle::Hud;
    if !space_supported {
        draft
            .model
            .preferences
            .general
            .unavailable
            .insert("application.layout-hud-space".to_owned(), String::new());
    }
    draft.section_controls(SectionId::Application)
}

fn row<'a>(rows: &'a [SectionControlDescriptor], id: &str) -> Option<&'a SectionControlDescriptor> {
    rows.iter().find(|row| row.id == id)
}

#[test]
fn a_platform_without_a_notification_gate_shows_no_status_or_settings_button() {
    let rows = application(NotificationAccess::NotApplicable, true);
    assert!(row(&rows, "application.notification-access").is_none());
    assert!(row(&rows, "application.open-notification-settings").is_none());
}

#[test]
fn an_allowed_notification_gate_shows_no_status_or_settings_button() {
    let rows = application(NotificationAccess::Granted, true);
    assert!(row(&rows, "application.notification-access").is_none());
    assert!(row(&rows, "application.open-notification-settings").is_none());
}

#[test]
fn an_unauthorized_notification_gate_shows_the_status_and_the_settings_button() {
    for (access, expected_id) in [
        (
            NotificationAccess::NotDetermined,
            tessera_i18n::ids::UI_NOTIFICATION_ACCESS_NOT_DETERMINED,
        ),
        (
            NotificationAccess::Denied,
            tessera_i18n::ids::UI_NOTIFICATION_ACCESS_DENIED,
        ),
        (
            NotificationAccess::AlertsOff,
            tessera_i18n::ids::UI_NOTIFICATION_ACCESS_ALERTS_OFF,
        ),
    ] {
        let rows = application(access, true);
        let status = row(&rows, "application.notification-access").expect("status row");
        assert_eq!(status.label_id, Some(expected_id), "{access:?}");
        assert!(
            row(&rows, "application.open-notification-settings").is_some(),
            "{access:?}"
        );
    }
}

#[test]
fn a_session_that_reports_no_workspace_switches_leaves_the_space_hud_row_out() {
    let rows = application(NotificationAccess::NotApplicable, false);
    assert!(row(&rows, "application.layout-hud-space").is_none());
    assert!(row(&rows, "application.layout-hud").is_some());

    let supported = application(NotificationAccess::NotApplicable, true);
    assert!(row(&supported, "application.layout-hud-space").is_some());
}

#[test]
fn the_login_items_button_shows_only_while_the_system_waits_for_approval() {
    use tessera_ui::autostart::{AutostartError, AutostartState};
    let rows_for = |state| {
        let mut draft = PreferencesDraft::for_locale("en");
        draft.model.preferences.application.autostart = state;
        draft.section_controls(SectionId::Application)
    };
    let waiting = rows_for(AutostartState::Unavailable {
        reason: AutostartError::ApprovalRequired,
    });
    assert!(row(&waiting, "application.open-autostart-settings").is_some());
    for state in [
        AutostartState::Enabled,
        AutostartState::Disabled,
        AutostartState::Unavailable {
            reason: AutostartError::Unsupported("test"),
        },
    ] {
        assert!(row(&rows_for(state), "application.open-autostart-settings").is_none());
    }
}

#[test]
fn an_accepted_channel_edit_rebuilds_the_page_that_lists_the_overlay_rows() {
    use tessera_settings::NotificationStyle;
    use tessera_ui::preferences::edit::{ControlId, rebuilds_page};
    assert!(rebuilds_page(Some(ControlId::NotificationStyle.id())));
    assert!(rebuilds_page(Some(ControlId::McpEnabled.id())));
    assert!(rebuilds_page(Some(ControlId::McpMode.id())));
    assert!(!rebuilds_page(Some(ControlId::McpToolsScope.id())));
    assert!(!rebuilds_page(None));

    // The rows a rebuilt page lists follow the channel in the model.
    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences.general.notification_style = NotificationStyle::System;
    let system = draft.section_controls(SectionId::Application);
    assert!(row(&system, "application.layout-hud").is_none());
    draft.model.preferences.general.notification_style = NotificationStyle::Hud;
    let hud = draft.section_controls(SectionId::Application);
    assert!(row(&hud, "application.layout-hud").is_some());
}
