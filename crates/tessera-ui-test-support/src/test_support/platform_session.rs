// SPDX-License-Identifier: GPL-3.0-or-later
//! The session a platform's previews and the page sweep build the preferences for: its wording,
//! the controls its window system leaves out and whether it offers area rules.

use tessera_i18n::Localizer;

use crate::Platform;
use crate::preferences::{DesktopFacts, PreferencesModel, unavailable_for_desktop};

/// The desktop facts the previews of `platform` stand for. Linux, and a platform added later
/// until it gets its own facts, is the X11/xfwm4 session, which backs every control.
pub fn desktop_facts(platform: Platform) -> DesktopFacts {
    let limits = crate::desktop_limits(Some(platform));
    match platform {
        Platform::MacOs => DesktopFacts {
            limits,
            work_area_source: Some(tessera_core::WorkAreaSource::PlatformEnforcedReservation),
            has_builtin_output: true,
            in_flatpak_sandbox: false,
            enumerates_workspaces: false,
            // The window system cannot send a window to a Space, so the Rules page offers no area rules.
            moves_to_workspace: false,
        },
        Platform::Windows => DesktopFacts {
            limits,
            work_area_source: Some(tessera_core::WorkAreaSource::TesseraComputedFromReservations),
            has_builtin_output: false,
            in_flatpak_sandbox: false,
            enumerates_workspaces: false,
            moves_to_workspace: false,
        },
        _ => DesktopFacts {
            limits,
            work_area_source: Some(tessera_core::WorkAreaSource::TesseraComputedFromReservations),
            has_builtin_output: false,
            in_flatpak_sandbox: false,
            enumerates_workspaces: true,
            moves_to_workspace: true,
        },
    }
}

/// Sets on `model` what the core derives from `platform`'s session, as `tessera-app` wires it:
/// the wording, the unavailable controls and, where windows cannot be sent to an area, the
/// reason the Rules page offers no area rules.
pub fn apply_platform_session(
    model: &mut PreferencesModel,
    localizer: &Localizer,
    platform: Platform,
) {
    let facts = desktop_facts(platform);
    model.general.terms = crate::session_terms(Some(platform));
    model.general.unavailable = unavailable_for_desktop(localizer, &facts);
    model.general.workspace_assignments_unsupported =
        (!facts.moves_to_workspace).then(|| localizer.text("ui-workspace-assignments-unsupported"));
}
