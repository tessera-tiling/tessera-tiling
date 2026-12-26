// SPDX-License-Identifier: GPL-3.0-or-later
//! A settings change in a running session leaves the session equal to one
//! started from the file that change saved.

use rstest::rstest;
use tessera_app::wiring::{App, Input};
use tessera_app_test_support::assert_eq;
use tessera_core::layout::LayoutId;
use tessera_settings::SmartGapsMode;
use tessera_ui::{Margins, PreferencesChange};

use super::{common::apply_change, create_test_session, load_headless_session};

/// What the configuration decides in a session: the policy, the layout of
/// every slot and the presets.
fn projected(session: &App) -> impl std::fmt::Debug + PartialEq + use<> {
    let state = session.state();
    (
        (*state.policy).clone(),
        state.layouts().clone(),
        state.presets.clone(),
    )
}

#[rstest]
#[case::margins(PreferencesChange::SetMargins(Margins { top: 14, right: 14, bottom: 14, left: 14 }))]
#[case::window_margins(PreferencesChange::SetWindowMargins(true))]
#[case::smart_window_margins(PreferencesChange::SetSmartWindowMargins(true))]
#[case::padding(PreferencesChange::SetPadding(20))]
#[case::padding_sides(PreferencesChange::SetPaddingSides { top: 4, right: 8, bottom: 12, left: 16 })]
#[case::minimum_width(PreferencesChange::SetWindowMinimumWidth(120))]
#[case::minimum_height(PreferencesChange::SetWindowMinimumHeight(90))]
#[case::builtin_padding(PreferencesChange::SetDisablePaddingOnBuiltinDisplay(true))]
#[case::smart_gaps(PreferencesChange::SetSmartGaps(SmartGapsMode::SingleTiled))]
#[case::layout_hud(PreferencesChange::SetEnablesLayoutHud(false))]
#[case::layout_hud_on_space_change(PreferencesChange::SetEnablesLayoutHudOnSpaceChange(false))]
#[case::window_count_hud(PreferencesChange::SetEnablesWindowCountHud(false))]
#[case::focus_follows_mouse(PreferencesChange::SetFocusFollowsMouse(true))]
#[case::new_windows_to_main(PreferencesChange::SetNewWindowsToMain(true))]
#[case::follow_space_thrown_windows(PreferencesChange::SetFollowSpaceThrownWindows(true))]
#[case::return_monitor(PreferencesChange::SetReturnMonitor(false))]
#[case::workspace_auto_back_and_forth(PreferencesChange::SetWorkspaceAutoBackAndForth(true))]
#[case::window_max_count(PreferencesChange::SetWindowMaxCount(3))]
#[case::tiling_enabled(PreferencesChange::SetTilingEnabled(false))]
#[case::centered_max_width(PreferencesChange::SetCenteredMaxWidth(45))]
#[case::adaptive_column_min_width(PreferencesChange::SetAdaptiveColumnMinWidth(300))]
#[case::window_resize_step(PreferencesChange::SetWindowResizeStep(10.0))]
#[case::layout_cycle(PreferencesChange::SetLayoutCycle(vec![LayoutId::Wide, LayoutId::Tall]))]
#[case::select_layout(PreferencesChange::SelectLayout(LayoutId::Wide))]
#[case::main_pane_count(PreferencesChange::SetMainPaneCount(2))]
#[case::main_pane_ratio(PreferencesChange::SetMainPaneRatio(70))]
#[case::per_workspace_layouts(PreferencesChange::SetPerWorkspaceLayouts(true))]
fn change_equals_fresh_load(#[case] change: PreferencesChange) {
    let (mut running, config_path, _dir) = create_test_session().expect("a headless session");

    apply_change(&mut running, change).expect("the change is accepted");
    let expected = projected(&running);
    // A restart flushes the debounced save first, as a quit does.
    running
        .handle(Input::Shutdown)
        .result
        .expect("the session stops");

    let (fresh, _) = load_headless_session(config_path, "en").expect("the saved file loads");
    assert_eq!(projected(&fresh), expected);
}
