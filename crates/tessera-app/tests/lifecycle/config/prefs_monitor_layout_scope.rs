// SPDX-License-Identifier: GPL-3.0-or-later
//! A layout picked for one monitor in the preferences reaches that monitor only.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use tessera_config::load_config;
use tessera_core::layout::LayoutId;
use tessera_core::{ArrangementMode, OutputId, TilingScope};

fn id(fx: &Fixture, name: &str) -> OutputId {
    fx.session
        .output_names()
        .into_iter()
        .find(|(_, n)| n == name)
        .unwrap()
        .0
}
use tessera_ui::PreferencesChange;

const SHARED: &str = "per-workspace-layouts: false\nlayouts:\n  - tall\n  - wide\n";
const PER_WORKSPACE: &str = "per-workspace-layouts: true\nlayouts:\n  - tall\n  - wide\n";

/// The first window (output A) is the active one, as when the user opens the preferences.
fn pick_for_b(config: &str, independent: bool) -> Fixture {
    let mut fx = fixture(config);
    if independent {
        apply_change(
            &mut fx.session,
            PreferencesChange::SetArrangement(tessera_ui::ArrangementChoice::IndependentPerOutput),
        )
        .unwrap();
    }
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceOutputLayout {
            workspace: 0,
            output: "B".to_owned(),
            layout: LayoutId::Column,
        },
    )
    .unwrap();
    fx.write_scheduled_save();
    fx
}

fn assert_only_b_changed(fx: &Fixture) {
    let (core_a, core_b) = (id(fx, "A"), id(fx, "B"));
    let state = fx.session.state();
    assert_eq!(
        state.policy.arrangement,
        ArrangementMode::IndependentPerOutput
    );
    assert_eq!(
        state.policy.scope,
        TilingScope::AllOutputs,
        "the pick must not narrow the scope"
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(core_b))].layout(),
        LayoutId::Column
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(core_a))].layout(),
        state.effective(None).layout()
    );
    assert_ne!(
        state.layouts()[&state.layout_slot(Some(core_a))].layout(),
        LayoutId::Column
    );
    let (saved, _) = load_config(&fx.config).unwrap();
    assert_eq!(
        saved.output_layouts().get("port-b"),
        Some(&LayoutId::Column)
    );
    assert_ne!(
        saved.output_layouts().get("port-a"),
        Some(&LayoutId::Column)
    );
    assert_ne!(
        saved.active_layout(),
        Some(LayoutId::Column),
        "a monitor pick is not the global layout"
    );
}

#[test]
fn a_monitor_pick_in_shared_arrangement_changes_only_that_monitor() {
    assert_only_b_changed(&pick_for_b(SHARED, false));
}

/// The monitor follows the pick, and the next save writes it.
#[test]
fn a_monitor_pick_whose_save_failed_stays() {
    let mut fx = fixture(SHARED);
    block_saves(&fx.config);
    let pick = PreferencesChange::SetWorkspaceOutputLayout {
        workspace: 0,
        output: "B".to_owned(),
        layout: LayoutId::Column,
    };
    assert!(apply_change(&mut fx.session, pick).is_err());
    std::fs::remove_dir(&fx.config).unwrap();
    apply_change(&mut fx.session, PreferencesChange::SetPadding(5)).unwrap();
    assert_only_b_changed(&fx);
}

#[test]
fn a_monitor_pick_in_independent_arrangement_changes_only_that_monitor() {
    assert_only_b_changed(&pick_for_b(SHARED, true));
}

#[test]
fn a_monitor_pick_with_per_workspace_memory_changes_only_that_monitor() {
    let fx = pick_for_b(PER_WORKSPACE, false);
    let (core_a, core_b) = (id(&fx, "A"), id(&fx, "B"));
    let state = fx.session.state();
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(core_b))].layout(),
        LayoutId::Column
    );
    assert_ne!(
        state.layouts()[&state.layout_slot(Some(core_a))].layout(),
        LayoutId::Column
    );
    let (saved, _) = load_config(&fx.config).unwrap();
    assert_eq!(
        saved.workspace_output_layout_entries(0)["port-b"].layout,
        LayoutId::Column
    );
    assert!(
        !saved
            .workspace_output_layout_entries(0)
            .get("port-a")
            .is_some_and(|e| e.layout == LayoutId::Column)
    );
}
