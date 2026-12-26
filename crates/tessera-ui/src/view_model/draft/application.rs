// SPDX-License-Identifier: GPL-3.0-or-later
//! The descriptors of the Application page.

use crate::preferences::edit::{self, ControlId, choice_options};
use crate::view_model::{
    ControlGroup, ControlKind, ControlOption, PreferencesDraft, SectionControlDescriptor,
    notification_overlay_rows_shown, notification_section, notification_style_message_id_on,
    theme_message_id, toggle_row,
};
use tessera_i18n::Localizer;
use tessera_i18n::Message;

impl PreferencesDraft {
    /// The Application page: how the interface looks,
    /// how Tessera starts and shows its icon, and the notices.
    pub(in crate::view_model) fn application_controls(
        &self,
        localizer: &Localizer,
    ) -> Vec<SectionControlDescriptor> {
        let general = &self.model.preferences.general;
        let group = |id: tessera_i18n::Message| ControlGroup {
            id,
            title: id.text(localizer),
        };
        // The overlay options only apply to the overlay channel; the saved
        // values stay when the channel changes.
        let overlay = notification_overlay_rows_shown(general.notification_style);
        let overlay_row = |id: &str, labels: (Message, Message), on: bool| {
            SectionControlDescriptor::catalog(
                localizer,
                id,
                ControlKind::Toggle,
                overlay,
                labels,
                on.to_string(),
            )
        };
        let autostart = &self.model.preferences.application.autostart;
        let theme_row = SectionControlDescriptor::catalog(
            localizer,
            ControlId::Theme.id(),
            ControlKind::Choice,
            true,
            (
                tessera_i18n::ids::UI_LABEL_THEME,
                tessera_i18n::ids::UI_DESCRIPTION_THEME,
            ),
            localizer.text(theme_message_id(general.theme).as_str()),
        )
        .with_choices(choice_options(
            ControlId::Theme.id(),
            &self.model.preferences,
        ));

        let accent_rows = [
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::AccentFollow.id(),
                ControlKind::Toggle,
                true,
                (
                    tessera_i18n::ids::UI_LABEL_ACCENT_FOLLOW,
                    tessera_i18n::ids::UI_DESCRIPTION_ACCENT_FOLLOW,
                ),
                general.accent_follow.to_string(),
            ),
            // The colour is only chosen while the system accent is not followed.
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::AccentColor.id(),
                ControlKind::Color,
                !general.accent_follow,
                (
                    tessera_i18n::ids::UI_LABEL_ACCENT_COLOR,
                    if general.accent_follow {
                        tessera_i18n::ids::UI_DESCRIPTION_ACCENT_COLOR_LOCKED
                    } else {
                        tessera_i18n::ids::UI_DESCRIPTION_ACCENT_COLOR
                    },
                ),
                crate::accent::swatch_hex(general.accent_follow, &general.accent_color),
            ),
        ];
        let language_and_look = [SectionControlDescriptor::catalog(
            localizer,
            ControlId::Language.id(),
            ControlKind::Choice,
            true,
            (
                tessera_i18n::ids::UI_LABEL_LANGUAGE,
                tessera_i18n::ids::UI_TOOLTIP_LANGUAGE,
            ),
            general
                .language
                .map(tessera_i18n::language_name)
                .unwrap_or_else(|| localizer.text("ui-language-auto")),
        )
        .with_choices(choice_options(
            ControlId::Language.id(),
            &self.model.preferences,
        ))]
        .into_iter()
        .chain([theme_row])
        .chain(accent_rows)
        .chain(self.ui_style_controls(localizer))
        .collect::<Vec<_>>();
        let access_rows = general
            .notification_access
            .status_message_id()
            .into_iter()
            .flat_map(|status_id| {
                [
                    SectionControlDescriptor::note(
                        ACCESS_NOTE,
                        Some(status_id),
                        status_id.text(localizer),
                    ),
                    SectionControlDescriptor::plain(
                        localizer,
                        ControlId::OpenNotificationSettings.id(),
                        ControlKind::Action,
                        true,
                        tessera_i18n::ids::UI_LABEL_OPEN_NOTIFICATION_SETTINGS,
                        String::new(),
                    ),
                ]
            });
        let notifications = [
            // The channel is picked between the two that stay in view, each one saying what
            // the reader gets: the row itself carries no sentence.
            SectionControlDescriptor::plain(
                localizer,
                ControlId::NotificationStyle.id(),
                ControlKind::Radio,
                true,
                tessera_i18n::ids::UI_LABEL_NOTIFICATION_STYLE,
                notification_style_message_id_on(
                    general.notification_style,
                    general.terms,
                    general.notice_style_label,
                )
                .text(localizer),
            )
            .with_options(
                notification_section(
                    general.notification_style,
                    general.terms,
                    general.notice_style_label,
                )
                .options
                .iter()
                .map(|option| {
                    ControlOption::explained(localizer, (option.label_id, option.help_id))
                })
                .collect(),
            ),
            overlay_row(
                ControlId::LayoutHud.id(),
                (
                    tessera_i18n::ids::UI_LABEL_ENABLES_LAYOUT_HUD,
                    tessera_i18n::ids::UI_TOOLTIP_ENABLES_LAYOUT_HUD,
                ),
                general.hud.enables_layout_hud,
            ),
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::LayoutHudSpace.id(),
                ControlKind::Toggle,
                overlay,
                (
                    tessera_i18n::ids::UI_LABEL_ENABLES_LAYOUT_HUD_ON_SPACE_CHANGE,
                    tessera_i18n::ids::UI_TOOLTIP_ENABLES_LAYOUT_HUD_ON_SPACE_CHANGE,
                ),
                general.hud.enables_layout_hud_on_space_change.to_string(),
            ),
        ]
        .into_iter()
        .chain([
            overlay_row(
                ControlId::WindowCountHud.id(),
                (
                    tessera_i18n::ids::UI_LABEL_ENABLES_WINDOW_COUNT_HUD,
                    tessera_i18n::ids::UI_TOOLTIP_ENABLES_WINDOW_COUNT_HUD,
                ),
                general.hud.enables_window_count_hud,
            ),
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::HudDuration.id(),
                ControlKind::Slider,
                overlay,
                (
                    tessera_i18n::ids::UI_LABEL_HUD_DURATION,
                    tessera_i18n::ids::UI_TOOLTIP_HUD_DURATION,
                ),
                general.hud.duration_ms.to_string(),
            )
            .with_unit(tessera_i18n::ids::UI_UNIT_MILLISECONDS),
            // The row names what it shows; the button says it too (`action_of`). The page
            // draws both inside the row of the channel, whatever place the list gives it.
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::TestNotification.id(),
                ControlKind::Action,
                true,
                (
                    tessera_i18n::ids::UI_LABEL_TEST_NOTIFICATION,
                    tessera_i18n::ids::UI_HELP_TEST_NOTIFICATION,
                ),
                String::new(),
            ),
        ])
        // The overlay controls follow the selected channel.
        .filter(|control| edit::overlay_row_shown(&control.id, &self.model.preferences))
        .collect::<Vec<_>>();
        let mut autostart_control = SectionControlDescriptor::catalog(
            localizer,
            ControlId::Autostart.id(),
            ControlKind::Toggle,
            !matches!(
                autostart,
                crate::autostart::AutostartState::Unavailable { .. }
            ),
            (
                tessera_i18n::ids::UI_LABEL_AUTOSTART,
                tessera_i18n::ids::UI_TOOLTIP_AUTOSTART,
            ),
            autostart.is_enabled().to_string(),
        );
        if let crate::autostart::AutostartState::Unavailable { reason } = autostart {
            autostart_control.description = reason.text(localizer);
        }
        let mut startup = vec![autostart_control];
        // When the system waits for the person to allow Tessera at login, and only its own
        // panel can grant it, the page carries the way there.
        if matches!(
            autostart,
            crate::autostart::AutostartState::Unavailable {
                reason: crate::autostart::AutostartError::ApprovalRequired
            }
        ) {
            startup.push(SectionControlDescriptor::plain(
                localizer,
                ControlId::OpenAutostartSettings.id(),
                ControlKind::Action,
                true,
                tessera_i18n::ids::UI_LABEL_OPEN_AUTOSTART_SETTINGS,
                String::new(),
            ));
        }
        let tray = vec![toggle_row(
            localizer,
            ControlId::ShowTrayIcon.id(),
            crate::preferences::navigation::show_icon_ids_on(general.terms),
            !general.hide_menu_bar_icon,
        )];

        // The header switch of the window: the page lists it for the search and the legacy
        // stacks; the shell tree holds it in the header ([`is_header_control`]).
        let organization = SectionControlDescriptor::plain(
            localizer,
            ControlId::Tiling.id(),
            ControlKind::Toggle,
            true,
            tessera_i18n::ids::UI_HEADER_TILING_SWITCH,
            self.model.preferences.tiling_enabled.to_string(),
        );
        let lists_areas = general.workspace_assignments_unsupported.is_none();
        let grouped = [
            (
                group(tessera_i18n::ids::UI_SECTION_APPLICATION_LANGUAGE_LOOK),
                language_and_look,
            ),
            // Startup and the tray icon are one group: both say how Tessera
            // shows up on the desktop.
            (
                group(tessera_i18n::ids::UI_SECTION_APPLICATION_STARTUP_TRAY),
                [startup, tray].concat(),
            ),
            (
                group(tessera_i18n::ids::UI_SECTION_APPLICATION_UPDATES),
                if general
                    .unavailable
                    .contains_key(ControlId::NotifyNewVersion.id())
                {
                    Vec::new()
                } else {
                    general.updates.rows(localizer)
                },
            ),
            (
                group(tessera_i18n::ids::UI_SECTION_APPLICATION_NOTIFICATIONS),
                notifications,
            ),
        ]
        .into_iter()
        .flat_map(|(group, controls)| {
            controls
                .into_iter()
                // The area line is for a session that lists areas, as in the rules page.
                .filter(|control| control.id != ControlId::LayoutHudSpace.id() || lists_areas)
                .map(move |control| control.in_group(&group))
        })
        .collect::<Vec<_>>();
        std::iter::once(organization)
            .chain(grouped)
            .chain(access_rows)
            .collect()
    }

    /// The look of the interface; the choice is saved and applied at the next start. A host with
    /// one look has nothing to choose, so the row is left out.
    fn ui_style_controls(&self, localizer: &Localizer) -> Vec<SectionControlDescriptor> {
        let general = &self.model.preferences.general;
        if !general.ui_style_offered() {
            return Vec::new();
        }
        vec![
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::UiStyle.id(),
                ControlKind::Choice,
                true,
                (
                    tessera_i18n::ids::UI_LABEL_UI_STYLE,
                    tessera_i18n::ids::UI_TOOLTIP_UI_STYLE,
                ),
                localizer.text(general.ui_style_label_id().as_str()),
            )
            .with_choices(choice_options(
                ControlId::UiStyle.id(),
                &self.model.preferences,
            )),
        ]
    }
}

/// The id of the status line the system keeps for the notification access.
pub(crate) const ACCESS_NOTE: &str = "application.notification-access";
