// SPDX-License-Identifier: GPL-3.0-or-later
//! With a layout per monitor, a custom layout arranges the monitor it was picked for. The other
//! monitor keeps its native layout, whichever of them has the focus.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use rstest::rstest;
use tessera_app_test_support::FakeCustomLayouts;
use tessera_core::layout::LayoutId;
use tessera_core::{ArrangementMode, Command, WorkspaceId};
use tessera_ui::PreferencesChange;
use tessera_ui::tray::TrayAction;

/// Two windows on each monitor, the focus on A and the custom layout `spiral` on A.
fn custom_on_a() -> Fixture {
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_B, rect(1010, 10, 300, 300)));
    // Window 4 is under the size that floats by default.
    let mut fx = fixture_with(
        "layouts: [column, row]\nfloat-small-windows: false\n",
        Some(inventory),
    );
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::IndependentPerOutput,
    )))
    .expect("the arrangement applies");
    fx.session
        .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(&[(
            "spiral", "x",
        )])));
    fx.handle(Input::Tray(TrayAction::SelectCustomLayout("spiral".into())))
        .expect("the custom layout applies");
    fx.shared.take();
    fx
}

fn moved(fx: &Fixture) -> Vec<u64> {
    let mut windows: Vec<u64> = requested_frames(&fx.shared.take())
        .into_iter()
        .map(|(window, ..)| window)
        .collect();
    windows.sort_unstable();
    windows.dedup();
    windows
}

#[test]
fn a_native_layout_still_arranges_the_other_monitor() {
    let mut fx = custom_on_a();
    let b = output_id(&fx.session, "B");
    fx.handle(Input::Command(Command::OnOutput {
        output: b,
        command: Box::new(Command::SelectLayout(LayoutId::Row)),
    }))
    .expect("the layout applies");
    assert_eq!(moved(&fx), [3, 4], "the windows of B follow its layout");
    assert_eq!(
        fx.session
            .custom_layout_of(Some(output_id(&fx.session, "A")))
            .map(|layout| layout.key.as_str()),
        Some("spiral"),
        "A keeps its custom layout"
    );
}

/// A built-in layout picked in Preferences, on the Layouts page for monitor A or on the card of
/// the area for all of it, arranges the windows of A, and a restart does not bring the custom
/// layout back.
#[rstest]
#[case::layouts_page(PreferencesChange::SetWorkspaceOutputLayout {
    workspace: 0,
    output: "A".to_owned(),
    layout: LayoutId::Row,
})]
#[case::areas_card(PreferencesChange::SetWorkspaceLayout { workspace: 0, layout: LayoutId::Row })]
fn a_built_in_layout_picked_in_preferences_replaces_the_custom_layout(
    #[case] change: PreferencesChange,
) {
    let mut fx = custom_on_a();
    apply_change(&mut fx.session, change).expect("the layout applies");
    fx.handle(Input::Tick).expect("the tick runs");

    assert_eq!(fx.session.stored_custom_key(), None);
    let moved = moved(&fx);
    assert!(moved.contains(&1) && moved.contains(&2), "{moved:?}");

    fx.handle(Input::Shutdown).expect("the session ends");
    let restarted = reopen(&fx.config, &fx.shared);
    assert_eq!(restarted.stored_custom_key(), None);
}

/// The card of an area that is not shown ends the custom layout of that area too.
#[test]
fn a_built_in_layout_picked_for_a_hidden_area_replaces_its_custom_layout() {
    let mut fx = fixture(CONFIG);
    fx.session
        .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(&[(
            "spiral", "x",
        )])));
    fx.handle(Input::Tray(TrayAction::SelectCustomLayout("spiral".into())))
        .expect("the custom layout applies");
    let select = |fx: &mut Fixture, workspace| {
        execute_confirmed(
            &mut fx.session,
            &fx.shared,
            Command::SelectWorkspace(WorkspaceId::new(workspace)),
        );
    };
    select(&mut fx, 1);

    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceLayout {
            workspace: 0,
            layout: LayoutId::Wide,
        },
    )
    .expect("the layout applies");

    select(&mut fx, 0);
    assert_eq!(fx.session.stored_custom_key(), None);
    assert_eq!(fx.session.state().shared_layout().layout, LayoutId::Wide);
}
