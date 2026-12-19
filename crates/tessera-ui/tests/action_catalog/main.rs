// SPDX-License-Identifier: GPL-3.0-or-later
//! The action catalog: the names it gives, the shortcuts it binds, the actions it
//! requests and the input it validates, without a GTK main loop or a display.

mod actions;
#[path = "../common/mod.rs"]
mod common;
mod coverage;
mod layouts;
mod shortcuts;
mod validation;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;

/// Every LayoutId variant in `tessera-core` (delegating to [`LayoutId::ALL`]).
const ALL_LAYOUT_IDS: [LayoutId; LayoutId::ALL.len()] = LayoutId::ALL;

/// A model whose session knows the outputs it lists.
fn test_model(outputs: Vec<&str>) -> PreferencesModel {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.outputs = outputs.into_iter().map(str::to_owned).collect();
    model
}
