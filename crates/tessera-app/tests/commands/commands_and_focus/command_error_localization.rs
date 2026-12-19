// SPDX-License-Identifier: GPL-3.0-or-later
//! A command the tiling core refused renders in the session language, not as
//! the core crate's English `Display`.

use tessera_app::AppError;
use tessera_core::CoreError;
use tessera_core::layout::LayoutError;
use tessera_i18n::Localizer;

#[test]
fn core_refusals_render_in_pt_br_without_english_text() {
    let localizer = Localizer::with_locale("pt-BR");
    let refusals = [
        CoreError::NoActiveWindow,
        CoreError::NoTiledWindows,
        CoreError::NoOutputs,
        CoreError::WorkspaceTopologyUnavailable,
        CoreError::InvalidMainPaneCount,
        CoreError::EmptyConfiguredLayouts,
        CoreError::InvalidResizeStep,
        CoreError::Layout(LayoutError::DegenerateGeometry),
    ];
    for refusal in refusals {
        let english = refusal.to_string();
        let error = AppError::command(&refusal);
        assert_eq!(error.detail(), None, "{refusal:?} leaks a detail");
        let rendered = error.render(&localizer);
        assert!(
            rendered.contains(&localizer.text(error.message_id())),
            "pt-BR phrase missing for {refusal:?}: {rendered}"
        );
        assert!(
            !rendered.contains(&english),
            "English Display leaked for {refusal:?}: {rendered}"
        );
    }
}
