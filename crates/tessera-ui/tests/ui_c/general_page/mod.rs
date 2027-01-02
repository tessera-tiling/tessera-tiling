// SPDX-License-Identifier: GPL-3.0-or-later
//! The General page of the neutral model against the GTK General tab
//! (`tessera-ui-gtk-toolkit/src/preferences/tabs/general.rs`): the same groups, the same
//! controls in the same order, and a search anchor that reaches a control.

mod application;
mod layouts;
mod mcp;
mod narrow;
mod spacing;
mod structure;

use tessera_ui::SectionId;
use tessera_ui::view_model::{PreferencesDraft, UiStyleChoice};

/// The groups of the Spacing page and the control ids each holds, in GTK
/// order. The look of the interface leads the page, outside any group.
const APPEARANCE: [(&str, &[&str]); 3] = [
    (
        "ui-section-spacing-between-windows",
        &[
            "tiling.outer-margins",
            "tiling.gap",
            "spacing.smart-margins",
        ],
    ),
    (
        "ui-section-spacing-screen-edges",
        &[
            "tiling.padding",
            "spacing.padding-top",
            "spacing.padding-right",
            "spacing.padding-bottom",
            "spacing.padding-left",
            "spacing.smart-gaps",
            "spacing.disable-padding",
        ],
    ),
    (
        "ui-section-spacing-usable-area",
        &["spacing.ignore-menu-bar"],
    ),
];

/// The groups of the Layouts page and the control ids each holds, in the order
/// the GTK page shows them (the gallery of "My layouts" and its preview have
/// no neutral control).
const LAYOUTS: [(&str, &[&str]); 4] = [
    (
        "ui-layouts-where-title",
        &["workspaces.per-workspace-layouts", "session.arrangement"],
    ),
    (
        "ui-section-layouts-initial",
        &[
            "tiling.layout",
            "general.restore-layouts",
            "layouts.suggestions-switch",
            "layouts.centered-max-width",
            "layouts.adaptive-min-column",
        ],
    ),
    (
        "ui-section-layouts-new-windows",
        &["layouts.new-windows-to-main", "layouts.resize-interval"],
    ),
    (
        "ui-section-layouts-capacity",
        &[
            "layouts.min-width",
            "layouts.min-height",
            "layouts.max-count",
            "layouts.overflow-policy",
            "layouts.overflow-hud-warning",
        ],
    ),
];

/// The groups of the Application page and the control ids each holds, in the
/// order they are shown in: the look of the interface, how Tessera starts
/// and shows its icon, and the notices.
const APPLICATION: [(&str, &[&str]); 4] = [
    (
        "ui-section-application-language-look",
        &[
            "application.language",
            "application.theme",
            "application.accent-follow",
            "application.accent-color",
            "application.ui-style",
        ],
    ),
    (
        "ui-section-application-startup-tray",
        &["application.autostart", "application.show-tray-icon"],
    ),
    (
        "ui-section-application-updates",
        &[
            "application.notify-new-version",
            "application.check-new-version",
        ],
    ),
    (
        "ui-section-application-notifications",
        &[
            "application.notification-style",
            "application.layout-hud",
            "application.layout-hud-space",
            "application.window-count-hud",
            "application.hud-duration",
            "application.test-notification",
        ],
    ),
];

/// `auto` and two providers: the least a host offers a look to choose between.
fn two_looks() -> Vec<UiStyleChoice> {
    let look = |name, label_id| UiStyleChoice {
        style: tessera_settings::UiStyle::new(name),
        label_id,
    };
    vec![
        UiStyleChoice::AUTO,
        look("gtk", tessera_i18n::ids::UI_UI_STYLE_GTK),
        look("adwaita", tessera_i18n::ids::UI_UI_STYLE_ADWAITA),
    ]
}

/// The controls of a page; the per-workspace rows depend on the session, so
/// they are not part of the fixed order.
fn controls(section: SectionId) -> Vec<(Option<tessera_i18n::Message>, String)> {
    // The overlay rows of the Application page are listed only on the HUD channel.
    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    draft.model.preferences.general.notification_style = tessera_settings::NotificationStyle::Hud;
    // The per-monitor switch is offered only with more than one monitor.
    draft.model.preferences.outputs = vec!["DP-1".to_owned(), "DP-2".to_owned()];
    // The look row is offered where the registry holds two providers besides `auto`.
    draft.model.preferences.general.ui_styles = two_looks();
    draft
        .section_controls(section)
        .into_iter()
        .filter(|control| !control.id.starts_with("workspaces.row."))
        .map(|control| (control.group.map(|group| group.id), control.id))
        .collect()
}

/// The controls of `section` in `locale` after `edit` changed the General model.
fn section_after(
    locale: &str,
    section: SectionId,
    edit: impl FnOnce(&mut tessera_ui::preferences::GeneralPaneModel),
) -> Vec<tessera_ui::view_model::SectionControlDescriptor> {
    let mut draft = PreferencesDraft::for_locale(locale);
    draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    edit(&mut draft.model.preferences.general);
    draft.section_controls(section)
}

/// The General controls of `locale` after `edit` changed the General model.
fn general_after(
    locale: &str,
    edit: impl FnOnce(&mut tessera_ui::preferences::GeneralPaneModel),
) -> Vec<tessera_ui::view_model::SectionControlDescriptor> {
    section_after(locale, SectionId::Spacing, edit)
}

fn find<'a>(
    controls: &'a [tessera_ui::view_model::SectionControlDescriptor],
    id: &str,
) -> Option<&'a tessera_ui::view_model::SectionControlDescriptor> {
    controls.iter().find(|control| control.id == id)
}
