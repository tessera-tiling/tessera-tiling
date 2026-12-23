// SPDX-License-Identifier: GPL-3.0-or-later
//! Whether a preview moves is the core's rule, declared once (S6): it moves while its scene has
//! a loop and the person has not asked for reduced motion. A library reads its own setting for
//! reduced motion and asks the scene; it never works the rule out from the loop length.

use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_ui::preview::build_scene;

#[test]
fn preview_animates() {
    let scene = build_scene(LayoutId::Tall, &LayoutOptions::default()).expect("Tall has a scene");
    assert!(scene.loop_ms() > 0, "the fixture scene has a loop");

    assert!(scene.animates(false), "a scene with a loop moves");
    assert!(
        !scene.animates(true),
        "reduced motion stops it, whatever its loop"
    );

    let mut still = scene.clone();
    still.enter_ms = 0;
    still.hold_ms = 0;
    still.exit_ms = 0;
    for window in &mut still.windows {
        window.enter_delay_ms = 0;
    }
    assert_eq!(still.loop_ms(), 0);
    assert!(
        !still.animates(false),
        "a scene with no loop never changes, so nothing ticks"
    );
}
