// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the status tray menu: its order, the state line, the exclusive
//! layout choice and the localized texts.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::{
    NoopTrayHandle, TrayAction, TrayActionCallback, TrayError, TrayFailure, TrayHandle,
    TrayLayoutPlace, TrayMenuItem, TrayMenuModel, TrayProvider, TrayShortcut, spawn_offered_or,
};
use tessera_ui::{SectionId, layout_label};

mod accelerators_and_tooltip;
mod menu_order;
mod radio_and_spawn;
mod support;

use support::*;

#[path = "../common/mod.rs"]
mod common;
use common::tray_tree::TreeItems;

/// The menu entries of a model with no shortcut, place or custom layout, from the tray Tree.
fn tree_items(
    localizer: &Localizer,
    tiling_enabled: bool,
    active_layout: LayoutId,
    layout_cycle: &[LayoutId],
) -> Vec<TrayMenuItem> {
    TrayMenuModel::new(tiling_enabled, active_layout, layout_cycle).tree_items(localizer)
}
