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
