// SPDX-License-Identifier: GPL-3.0-or-later
//! Catalog ids and the choices the notification and Appearance rows read.

use tessera_i18n::Message;
use tessera_settings::{
    McpMode, NotificationStyle, SmartGapsMode, ThemePreference, UiStyle, WindowDecorations,
};

/// One look the Appearance row offers: the value `ui-style` stores and the catalog id naming
/// it. [`ui_style_choices_for`] maps registered provider ids to their known looks.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UiStyleChoice {
    pub style: UiStyle,
    pub label_id: tessera_i18n::Message,
}

impl UiStyleChoice {
    /// `auto`: the session picks the best provider.
    pub const AUTO: Self = Self {
        style: UiStyle::AUTO,
        label_id: tessera_i18n::ids::UI_UI_STYLE_AUTO,
    };
}

/// The looks `providers` can serve: `auto`, then each known look in provider registry order.
pub fn ui_style_choices_for(providers: &[crate::UiProviderId]) -> Vec<UiStyleChoice> {
    let looks = providers.iter().flat_map(|provider| {
        crate::provider::UI_LOOKS
            .iter()
            .filter(move |look| look.provider == *provider)
            .map(|look| UiStyleChoice {
                style: UiStyle::new(look.name),
                label_id: look.label_id,
            })
    });
    std::iter::once(UiStyleChoice::AUTO).chain(looks).collect()
}

/// The known style named by `name`, matching the override's case-insensitive semantics.
pub fn ui_style_for_name(name: &str) -> Option<UiStyle> {
    crate::provider::UI_LOOKS
        .iter()
        .find(|look| look.name.eq_ignore_ascii_case(name))
        .map(|look| UiStyle::new(look.name))
}

/// The catalog id naming a `window-decorations` value.
pub const fn window_decorations_message_id(
    decorations: WindowDecorations,
) -> tessera_i18n::Message {
    match decorations {
        WindowDecorations::Keep => tessera_i18n::ids::UI_WINDOW_DECORATIONS_KEEP,
        WindowDecorations::HideTiled => tessera_i18n::ids::UI_WINDOW_DECORATIONS_HIDE_TILED,
    }
}

/// The `window-decorations` values a screen offers, in display order. A choice index
/// in [`crate::preferences::edit::Edit::Choice`] counts into this list.
pub const WINDOW_DECORATIONS_CHOICES: [WindowDecorations; 2] =
    [WindowDecorations::Keep, WindowDecorations::HideTiled];

/// The catalog id naming a `smart-gaps` value.
pub const fn smart_gaps_message_id(mode: SmartGapsMode) -> tessera_i18n::Message {
    match mode {
        SmartGapsMode::Off => tessera_i18n::ids::UI_SMART_GAPS_OFF,
        SmartGapsMode::SingleTiled => tessera_i18n::ids::UI_SMART_GAPS_SINGLE_TILED,
        SmartGapsMode::SingleOrZoomed => tessera_i18n::ids::UI_SMART_GAPS_SINGLE_OR_ZOOMED,
    }
}

/// The `smart-gaps` values offered in Appearance, in display order.
pub const SMART_GAPS_CHOICES: [SmartGapsMode; 3] = [
    SmartGapsMode::Off,
    SmartGapsMode::SingleTiled,
    SmartGapsMode::SingleOrZoomed,
];

/// The catalog id naming a `theme` value.
pub const fn theme_message_id(theme: ThemePreference) -> tessera_i18n::Message {
    match theme {
        ThemePreference::Auto => tessera_i18n::ids::UI_CHOICE_THEME_AUTO,
        ThemePreference::Light => tessera_i18n::ids::UI_CHOICE_THEME_LIGHT,
        ThemePreference::Dark => tessera_i18n::ids::UI_CHOICE_THEME_DARK,
    }
}

/// The `theme` values offered in Application, in display order.
pub const THEME_CHOICES: [ThemePreference; 3] = [
    ThemePreference::Auto,
    ThemePreference::Light,
    ThemePreference::Dark,
];

/// Catalog id of the selected notification channel, with the label supplied by the session.
pub const fn notification_style_message_id_on(
    style: NotificationStyle,
    terms: crate::preferences::SessionTerms,
    label: Option<crate::provider::StyleLabel>,
) -> tessera_i18n::Message {
    use crate::preferences::SystemNotices;
    match (style, terms.system_notices, label) {
        (NotificationStyle::System, SystemNotices::NotificationCenter, _) => {
            tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_MACOS
        }
        (NotificationStyle::System, SystemNotices::ToastArea, _) => {
            tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_WINDOWS
        }
        (NotificationStyle::System, _, Some(label)) => label.0,
        (NotificationStyle::System, _, None) => tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM,
        (NotificationStyle::Hud, _, _) => tessera_i18n::ids::UI_NOTIFICATION_STYLE_HUD,
    }
}

/// One notice channel offered by the Notifications section.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NotificationChoice {
    pub style: NotificationStyle,
    pub label_id: tessera_i18n::Message,
    pub help_id: Message,
    pub selected: bool,
}

/// The Notifications section's channel choice: the options in display order, and whether the
/// overlay rows that depend on the overlay channel are shown.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NotificationSection {
    pub options: Vec<NotificationChoice>,
    pub overlay_rows_shown: bool,
}

impl NotificationSection {
    /// Index of the selected option.
    pub fn selected(&self) -> usize {
        self.options
            .iter()
            .position(|option| option.selected)
            .unwrap_or(0)
    }
}

/// Whether the overlay sub-rows (layout HUD, window count, duration) are offered on `style`.
pub const fn notification_overlay_rows_shown(style: NotificationStyle) -> bool {
    matches!(style, NotificationStyle::Hud)
}

/// The Notifications channel choice for the saved `style` and the session's possible label.
pub fn notification_section(
    style: NotificationStyle,
    terms: crate::preferences::SessionTerms,
    label: Option<crate::provider::StyleLabel>,
) -> NotificationSection {
    NotificationSection {
        options: crate::preferences::edit::NOTIFICATION_STYLES
            .iter()
            .map(|&option| NotificationChoice {
                style: option,
                label_id: notification_style_message_id_on(option, terms, label),
                help_id: match option {
                    NotificationStyle::Hud => tessera_i18n::ids::UI_NOTIFICATION_STYLE_OVERLAY_HELP,
                    NotificationStyle::System => {
                        tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_HELP
                    }
                },
                selected: option == style,
            })
            .collect(),
        overlay_rows_shown: notification_overlay_rows_shown(style),
    }
}

/// The catalog id naming an `mcp-mode` value.
pub const fn mcp_mode_message(mode: McpMode) -> tessera_i18n::Message {
    match mode {
        McpMode::ReadOnly => tessera_i18n::ids::UI_PREFERENCES_MCP_MODE_READ_ONLY,
        McpMode::Control => tessera_i18n::ids::UI_PREFERENCES_MCP_MODE_CONTROL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UiProviderId;

    #[test]
    fn ui_style_choices_follow_provider_registry_order() {
        let choices = ui_style_choices_for(&[
            UiProviderId::ADWAITA,
            UiProviderId::new("unlabelled"),
            UiProviderId::GTK,
            UiProviderId::new("winui"),
            UiProviderId::QT,
            UiProviderId::new("appkit"),
        ]);
        let seen: Vec<(&str, &str)> = choices
            .iter()
            .map(|choice| (choice.style.as_str(), choice.label_id.as_str()))
            .collect();
        assert_eq!(
            seen,
            [
                ("auto", "ui-ui-style-auto"),
                ("adwaita", "ui-ui-style-adwaita"),
                ("gtk", "ui-ui-style-gtk"),
                ("winui", "ui-ui-style-winui"),
                ("qt", "ui-ui-style-qt"),
                ("appkit", "ui-ui-style-appkit"),
            ]
        );
    }

    #[test]
    fn ui_style_lookup_is_case_insensitive_and_rejects_unknown() {
        assert_eq!(ui_style_for_name("WinUI"), Some(UiStyle::new("winui")));
        assert_eq!(ui_style_for_name("unknown"), None);
    }
}
