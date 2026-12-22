// SPDX-License-Identifier: GPL-3.0-or-later
//! With a layout per monitor, a custom layout arranges the monitor it was picked for. The other
//! monitor keeps its native layout, whichever of them has the focus.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use tessera_app_test_support::FakeCustomLayouts;
use tessera_core::layout::LayoutId;
use tessera_core::{ArrangementMode, Command};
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
        fx.session.custom_layout().map(|layout| layout.key.as_str()),
        Some("spiral"),
        "A keeps its custom layout"
    );
}
