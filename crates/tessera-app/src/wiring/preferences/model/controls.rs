// SPDX-License-Identifier: GPL-3.0-or-later
//! The controls the session cannot back.

/// The controls the session cannot back, by control id. A preference that changes nothing is
/// left off every provider's page (`GeneralPaneModel::control_offered`), never saved in silence.
pub(crate) fn unavailable_controls(
    backend: &tessera_backend::BackendSession,
    localizer: &tessera_i18n::Localizer,
    in_flatpak_sandbox: bool,
    platform: Option<tessera_ui::Platform>,
) -> std::collections::BTreeMap<String, String> {
    use tessera_backend::BackendOperation;
    use tessera_ui::preferences::{DesktopFacts, unavailable_for_desktop};
    let capabilities = backend.capabilities();
    // The window server keeps windows below the menu bar and the notch, and a Mac without a
    // built-in display has no screen to take the padding from. The throw rows of the Shortcuts
    // page follow the workspace move, and the same two capabilities leave their chords
    // unregistered (`App::backend_performs`).
    let mut rows = unavailable_for_desktop(
        localizer,
        &DesktopFacts {
            limits: tessera_ui::desktop_limits(platform),
            work_area_source: backend
                .output_geometry()
                .ok()
                .map(|geometry| geometry.work_area_source()),
            has_builtin_output: backend.builtin_output().is_some(),
            in_flatpak_sandbox,
            enumerates_workspaces: backend.workspace_enumeration().is_ok(),
            moves_to_workspace: capabilities.is_available(BackendOperation::WindowWorkspaceMove)
                && capabilities.is_available(BackendOperation::WorkspaceEnumerate),
        },
    );
    if !backend
        .capabilities()
        .is_available(BackendOperation::WindowPick)
    {
        rows.insert(
            "rules.click-picker".to_owned(),
            localizer.text("ui-unavailable-window-pick"),
        );
    }
    rows
}
