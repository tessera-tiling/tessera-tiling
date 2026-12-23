// SPDX-License-Identifier: GPL-3.0-or-later
//! A start asks for no frame in an area whose layout is Floating, whatever layout was the last one
//! in use.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use rstest::rstest;

/// The frames a start asks for, by window, up to its first tick.
fn asked_at_start(config: &str) -> Vec<String> {
    let fx = fixture_off_plan(config);
    let mut later = reopen(&fx.config, &fx.shared);
    for input in [Input::Start, Input::Tick] {
        later.handle(input).result.expect("the session starts");
    }
    let mut log = fx.shared.take();
    log.retain(|entry| entry.starts_with("geometry:"));
    log
}

#[rstest]
#[case::one_layout_for_every_monitor("independent-layouts-per-output: false\n")]
#[case::one_per_monitor("independent-layouts-per-output: true\n")]
fn a_floating_area_keeps_its_windows_at_a_start(#[case] arrangement: &str) {
    let config = |layout: &str| {
        format!(
            "{arrangement}layouts: [tall, wide]\nactive-layout: tall\nfloat-small-windows: false\n\
             tessera-workspace-layouts:\n  \"0\":\n    layout: {layout}\n    \
             outputs: {{ A: {layout}, B: {layout} }}\n"
        )
    };
    assert_ne!(
        asked_at_start(&config("wide")),
        Vec::<String>::new(),
        "a tiled area is arranged"
    );
    assert_eq!(asked_at_start(&config("floating")), Vec::<String>::new());
}

const LAST_IN_USE: &str = "layouts: [tall, floating]\nactive-layout: tall\n";

#[rstest]
#[case::a_workspace_that_stores_its_layout_alone("tessera-workspace-layouts:\n  \"0\": floating\n")]
#[case::monitors_unlike_their_workspace(
    "independent-layouts-per-output: true\ntessera-workspace-layouts:\n  \"0\":\n    layout: tall\n    outputs: { A: floating, B: floating }\n"
)]
#[case::a_layout_per_monitor_for_every_workspace(
    "per-workspace-layouts: false\nindependent-layouts-per-output: true\ntessera-output-layouts: { A: floating, B: floating }\n"
)]
fn every_stored_form_of_a_floating_area_holds_at_a_start(#[case] stored: &str) {
    let asked = asked_at_start(&format!("{LAST_IN_USE}{stored}"));
    assert_eq!(asked, Vec::<String>::new());
}

#[test]
fn a_start_tiles_the_areas_beside_a_floating_one() {
    let asked = asked_at_start(&format!(
        "{LAST_IN_USE}independent-layouts-per-output: true\ntessera-workspace-layouts:\n  \"0\":\n    layout: tall\n    outputs: {{ A: tall, B: floating }}\n"
    ));
    assert_ne!(asked, Vec::<String>::new(), "the tiled area is arranged");
}
