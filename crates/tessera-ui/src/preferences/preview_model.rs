// SPDX-License-Identifier: GPL-3.0-or-later
//! The controls a desktop cannot back, derived from facts about it, so the application and a
//! provider's preview name the same unavailable rows with the same reasons.

use super::edit::ControlId;
use std::collections::BTreeMap;
use tessera_i18n::Localizer;

/// Populate the sample monitors shown by provider previews.
pub fn preview_monitors(model: &mut super::PreferencesModel) {
    model.monitors = vec![(1, "Primary".to_owned()), (2, "Vertical".to_owned())];
    model.outputs = model
        .monitors
        .iter()
        .map(|(_, name)| name.clone())
        .collect();
    model.monitor_move_targets = model.monitors.clone();
    model.monitor_sizes = [(1, (2560, 1440)), (2, (1080, 1920))].into();
    model.monitor_connectors = [(1, Some("DP-2".to_owned())), (2, Some("DP-0".to_owned()))].into();
    model.focused_output = Some(1);
}

/// Why the workspaces of a window system are never listed, when one reason covers every row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkspaceLimit {
    /// Virtual desktops are not listed and other applications' windows are not moved.
    UnlistedDesktops,
    /// No public API reaches the workspaces.
    NoPublicApi,
}

impl WorkspaceLimit {
    /// The catalog id of the one reason.
    pub const fn reason_id(self) -> tessera_i18n::Message {
        match self {
            Self::UnlistedDesktops => tessera_i18n::ids::UI_UNAVAILABLE_WORKSPACES_WINDOWS,
            Self::NoPublicApi => tessera_i18n::ids::UI_UNAVAILABLE_WORKSPACES_MACOS,
        }
    }
}

/// What a window system cannot back whatever its backend reports; the composition root derives
/// it once per session kind (`desktop_limits`). `Default` is no limit.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DesktopLimits {
    /// The embedded MCP listener cannot run.
    pub no_mcp: bool,
    /// `<Primary>` stands for Command, not Control.
    pub primary_is_command: bool,
    /// The padding option needs a built-in display to take the padding from.
    pub padding_needs_builtin_output: bool,
    /// The one reason of every workspace row, if the system gives one.
    pub workspaces: Option<WorkspaceLimit>,
}

/// What the unavailable list depends on; the application reads them from its backend, a preview
/// states them for the desktop it draws.
#[derive(Clone, Copy, Debug)]
pub struct DesktopFacts {
    pub limits: DesktopLimits,
    /// Who keeps windows clear of the reserved screen edges; `None` when the
    /// backend reads no output geometry.
    pub work_area_source: Option<tessera_core::WorkAreaSource>,
    /// A built-in display exists to take the padding from.
    pub has_builtin_output: bool,
    /// The application runs inside the Flatpak sandbox.
    pub in_flatpak_sandbox: bool,
    /// Workspaces can be listed and told apart.
    pub enumerates_workspaces: bool,
    /// A window can be sent to a workspace and the workspaces listed.
    pub moves_to_workspace: bool,
}

/// Why a workspace row is unavailable: `id` names the reason, except where `limit` gives one
/// reason for all of them.
pub fn workspace_reason(
    localizer: &Localizer,
    id: tessera_i18n::Message,
    limit: Option<WorkspaceLimit>,
) -> String {
    workspace_reason_with(localizer, id, limit.map(WorkspaceLimit::reason_id))
}

/// [`workspace_reason`] with the one reason of the system already chosen.
pub fn workspace_reason_with(
    localizer: &Localizer,
    id: tessera_i18n::Message,
    one: Option<tessera_i18n::Message>,
) -> String {
    one.unwrap_or(id).text(localizer)
}

/// The rows that need workspaces to tell apart.
pub fn workspace_rows() -> impl Iterator<Item = String> {
    [
        ControlId::FollowThrown,
        ControlId::WorkspaceAutoBackAndForth,
        ControlId::PerWorkspaceLayouts,
    ]
    .into_iter()
    .map(|id| id.id().to_owned())
}

/// The controls `facts` leaves unbacked, by control id, with the reason each is not offered.
pub fn unavailable_for_desktop(
    localizer: &Localizer,
    facts: &DesktopFacts,
) -> BTreeMap<String, String> {
    let mut rows = BTreeMap::new();
    if facts.work_area_source == Some(tessera_core::WorkAreaSource::PlatformEnforcedReservation) {
        rows.insert(
            ControlId::IgnoreMenuBar.id().to_owned(),
            tessera_i18n::ids::UI_UNAVAILABLE_USABLE_AREA.text(localizer),
        );
    }
    if facts.limits.padding_needs_builtin_output && !facts.has_builtin_output {
        rows.insert(
            ControlId::DisablePadding.id().to_owned(),
            tessera_i18n::ids::UI_UNAVAILABLE_BUILTIN_DISPLAY.text(localizer),
        );
    }
    if facts.limits.no_mcp {
        let reason = tessera_i18n::ids::UI_UNAVAILABLE_MCP_WINDOWS.text(localizer);
        rows.extend(
            [ControlId::McpEnabled, ControlId::McpMode]
                .into_iter()
                .map(|id| (id.id().to_owned(), reason.clone())),
        );
    }
    if facts.in_flatpak_sandbox {
        for id in [ControlId::CheckNewVersion, ControlId::NotifyNewVersion] {
            rows.insert(
                id.id().to_owned(),
                tessera_i18n::ids::UI_UNAVAILABLE_NEW_VERSION_FLATPAK.text(localizer),
            );
        }
        rows.insert(
            ControlId::Autostart.id().to_owned(),
            tessera_i18n::ids::UI_UNAVAILABLE_AUTOSTART_FLATPAK.text(localizer),
        );
    }
    if !facts.moves_to_workspace {
        rows.insert(
            crate::preferences::edit::ASSIGNMENTS.to_owned(),
            workspace_reason(
                localizer,
                tessera_i18n::ids::UI_UNAVAILABLE_WORKSPACE_MOVE,
                facts.limits.workspaces,
            ),
        );
    }
    if !facts.enumerates_workspaces {
        rows.insert(
            ControlId::LayoutHudSpace.id().to_owned(),
            workspace_reason(
                localizer,
                tessera_i18n::ids::UI_UNAVAILABLE_WORKSPACE_SWITCHES,
                facts.limits.workspaces,
            ),
        );
        let reason = workspace_reason(
            localizer,
            tessera_i18n::ids::UI_UNAVAILABLE_WORKSPACES,
            facts.limits.workspaces,
        );
        rows.extend(workspace_rows().map(|id| (id, reason.clone())));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    const MENU_BAR_SYSTEM: DesktopLimits = DesktopLimits {
        no_mcp: false,
        primary_is_command: true,
        padding_needs_builtin_output: true,
        workspaces: Some(WorkspaceLimit::NoPublicApi),
    };
    const TASKBAR_SYSTEM: DesktopLimits = DesktopLimits {
        no_mcp: true,
        primary_is_command: false,
        padding_needs_builtin_output: false,
        workspaces: Some(WorkspaceLimit::UnlistedDesktops),
    };

    fn facts(limits: DesktopLimits, enumerates: bool) -> DesktopFacts {
        DesktopFacts {
            limits,
            work_area_source: Some(if limits == MENU_BAR_SYSTEM {
                tessera_core::WorkAreaSource::PlatformEnforcedReservation
            } else {
                tessera_core::WorkAreaSource::TesseraComputedFromReservations
            }),
            has_builtin_output: true,
            in_flatpak_sandbox: false,
            enumerates_workspaces: enumerates,
            moves_to_workspace: enumerates,
        }
    }

    /// A system with no public workspace API: every workspace row gives its one reason, and the
    /// struts of its window server take the usable-area option away.
    #[test]
    fn a_system_without_a_workspace_api_leaves_the_workspace_rows_and_the_menu_bar_option_unbacked()
    {
        let en = Localizer::with_locale("en");
        let rows = unavailable_for_desktop(&en, &facts(MENU_BAR_SYSTEM, false));
        let one = en.text("ui-unavailable-workspaces-macos");
        let mut want = vec![
            ControlId::IgnoreMenuBar.id().to_owned(),
            ControlId::LayoutHudSpace.id().to_owned(),
            crate::preferences::edit::ASSIGNMENTS.to_owned(),
        ];
        want.extend(workspace_rows());
        want.sort();
        assert_eq!(rows.keys().cloned().collect::<Vec<_>>(), want);
        assert_eq!(rows[crate::preferences::edit::ASSIGNMENTS], one);
        assert_eq!(rows["workspaces.follow-thrown"], one);
        assert_eq!(
            rows[ControlId::IgnoreMenuBar.id()],
            en.text("ui-unavailable-usable-area")
        );
    }

    #[test]
    fn mcp_and_flatpak_policy_lives_with_desktop_facts() {
        let en = Localizer::with_locale("en");
        let mut limited = facts(TASKBAR_SYSTEM, true);
        limited.in_flatpak_sandbox = true;
        let rows = unavailable_for_desktop(&en, &limited);
        for id in [ControlId::McpEnabled, ControlId::McpMode] {
            assert_eq!(rows[id.id()], en.text("ui-unavailable-mcp-windows"));
        }
        assert_eq!(
            rows[ControlId::Autostart.id()],
            en.text("ui-unavailable-autostart-flatpak")
        );
    }

    #[test]
    fn a_desktop_that_enumerates_workspaces_backs_them() {
        let en = Localizer::with_locale("en");
        assert!(unavailable_for_desktop(&en, &facts(DesktopLimits::default(), true)).is_empty());
    }
}
