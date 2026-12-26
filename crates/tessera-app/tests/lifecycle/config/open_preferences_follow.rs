// SPDX-License-Identifier: GPL-3.0-or-later
//! An open Preferences window is told once about every value changed outside it, whatever
//! input changed it, and only when a value changed.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use rstest::rstest;
use tessera_core::layout::LayoutId;
use tessera_core::{ArrangementMode, Command, WorkspaceId};
use tessera_ui::PreferencesRefresh;
use tessera_ui::preferences_refresh;
use tessera_ui::tray::TrayAction;

const TWO_MONITORS: &str = "\
layouts: [column, tall, wide, grid]
tessera-workspace-layouts:
  \"0\":
    layout: grid
    outputs:
      A: { layout: column, main-pane-ratio: 0.305 }
      B: wide
";

fn action(id: &str) -> Input {
    Input::Action(id.to_owned())
}

fn told(fx: &mut Fixture) -> PreferencesRefresh {
    fx.handle(Input::Tick).expect("the tick runs");
    preferences_refresh(fx.session.take_preferences_changes())
}

#[rstest]
#[case::layout_shortcut(action("cycle-layout"))]
#[case::main_pane_shortcut(action("expand-main"))]
#[case::tiling_shortcut(action("toggle-tiling"))]
#[case::window_limit_shortcut(action("increase-window-max-count"))]
#[case::new_windows_command(Input::Command(Command::ToggleNewWindowsToMain))]
#[case::arrangement_command(Input::Command(Command::SelectArrangement(ArrangementMode::Shared)))]
#[case::tray_layout(Input::Tray(TrayAction::SelectLayout(LayoutId::Grid)))]
fn an_open_window_is_told_once_about_a_change_from_outside(#[case] input: Input) {
    let mut fx = fixture_with(TWO_MONITORS, Some(snapshot()));
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::IndependentPerOutput,
    )))
    .expect("the arrangement applies");
    told(&mut fx);
    assert_eq!(
        told(&mut fx),
        PreferencesRefresh::None,
        "nothing changed yet"
    );

    fx.handle(input).expect("the input applies");

    assert_eq!(told(&mut fx), PreferencesRefresh::Reread);
    assert_eq!(told(&mut fx), PreferencesRefresh::None, "told once");
}

#[test]
fn an_open_window_follows_the_workspace_and_a_reload() {
    let mut fx = fixture_with(TWO_MONITORS, Some(snapshot()));
    told(&mut fx);
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(1)),
    );
    assert_eq!(told(&mut fx), PreferencesRefresh::Reread, "the workspace");

    let text = std::fs::read_to_string(&fx.config).expect("the file reads");
    std::fs::write(&fx.config, format!("{text}window-max-count: 4\n")).expect("the file writes");
    fx.handle(Input::Reload).expect("the file reloads");
    assert_eq!(told(&mut fx), PreferencesRefresh::Reread, "the reload");
}
