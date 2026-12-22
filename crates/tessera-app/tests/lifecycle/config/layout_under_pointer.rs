// SPDX-License-Identifier: GPL-3.0-or-later
//! With focus follows mouse and a layout per monitor, a layout command changes the monitor under
//! the pointer. Every reader of the layout in use names that monitor's layout, not the one of the
//! monitor that still has the focus.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use tessera_app::wiring::{preferences_model, tray_model};
use tessera_app_test_support::FakeCustomLayouts;
use tessera_control::StateView;
use tessera_core::geometry::Point;
use tessera_core::layout::LayoutId;
use tessera_core::model::LayoutChoice;
use tessera_core::{ArrangementMode, Command};
use tessera_ui::PreferencesChange;
use tessera_ui::tray::TrayAction;

const TWO_MONITORS: &str = "\
layouts: [column, tall, wide, grid]
focus-follows-mouse: true
enables-layout-hud: true
tessera-workspace-layouts:
  \"0\":
    layout: tall
    outputs:
      A: column
      B: wide
";

/// The focus is on a window of A and the pointer on B.
fn pointer_on_b() -> Fixture {
    let mut fx = fixture_with(TWO_MONITORS, Some(snapshot()));
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::IndependentPerOutput,
    )))
    .expect("the arrangement applies");
    *fx.shared.pointer.lock().unwrap() = Some(Point { x: 1500, y: 400 });
    fx.handle(Input::Tick).expect("the tick runs");
    fx.take_feedback();
    fx
}

/// The layouts of A and B, as their windows are arranged.
fn in_force(fx: &Fixture) -> (LayoutId, LayoutId) {
    let layout = |name| {
        let output = output_id(&fx.session, name);
        fx.session
            .state()
            .output_layout(output)
            .expect("a layout")
            .layout
    };
    (layout("A"), layout("B"))
}

/// What the tray marks, Preferences shows and the CLI and the agents read.
fn shown(fx: &Fixture) -> (LayoutId, LayoutId, String) {
    (
        tray_model(&fx.session).active_layout,
        preferences_model(&fx.session).selected_layout,
        StateView::new(fx.session.state()).layout,
    )
}

#[test]
fn every_reader_follows_the_pointer_and_the_change() {
    let mut fx = pointer_on_b();
    assert_eq!(
        shown(&fx),
        (LayoutId::Wide, LayoutId::Wide, "wide".to_owned()),
        "before any command"
    );

    for (input, layout) in [
        (Input::Action("select-grid-layout".into()), LayoutId::Grid),
        (
            Input::Tray(TrayAction::SelectLayout(LayoutId::Tall)),
            LayoutId::Tall,
        ),
        (
            Input::Preferences(PreferencesChange::SelectLayout(LayoutId::Row)),
            LayoutId::Row,
        ),
        (
            Input::Command(Command::SelectLayout(LayoutId::Maximized)),
            LayoutId::Maximized,
        ),
    ] {
        fx.handle(input.clone()).expect("the input applies");
        assert_eq!(in_force(&fx), (LayoutId::Column, layout), "{input:?}");
        assert_eq!(
            shown(&fx),
            (layout, layout, layout.key().to_owned()),
            "{input:?}"
        );
    }
}

#[test]
fn the_hud_names_the_layout_the_shortcut_chose() {
    let mut fx = pointer_on_b();
    fx.handle(Input::Action("select-grid-layout".into()))
        .expect("the shortcut runs");
    let said = fx.take_feedback();
    assert!(said.iter().any(|text| text.contains("Grid")), "{said:?}");
}

#[test]
fn a_custom_layout_goes_to_the_monitor_a_native_one_goes_to() {
    let mut fx = pointer_on_b();
    fx.session
        .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(&[(
            "spiral", "x",
        )])));
    let choices = |fx: &Fixture| {
        ["A", "B"].map(|name| {
            let output = output_id(&fx.session, name);
            fx.session.state().layout_choice(Some(output)).cloned()
        })
    };

    fx.handle(Input::Tray(TrayAction::SelectCustomLayout("spiral".into())))
        .expect("the custom layout applies");
    assert_eq!(
        choices(&fx),
        [
            Some(LayoutChoice::Native),
            Some(LayoutChoice::Custom("spiral".to_owned()))
        ]
    );
    assert_eq!(
        tray_model(&fx.session).active_custom_layout.as_deref(),
        Some("spiral")
    );

    fx.handle(Input::Action("select-grid-layout".into()))
        .expect("the shortcut runs");
    assert_eq!(
        choices(&fx),
        [Some(LayoutChoice::Native), Some(LayoutChoice::Native)]
    );
    assert_eq!(in_force(&fx), (LayoutId::Column, LayoutId::Grid));
}
