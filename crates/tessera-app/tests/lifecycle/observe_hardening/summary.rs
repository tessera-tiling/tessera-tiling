// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn divergences_summary_lists_only_real_divergences_and_outcomes_have_their_own_field() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\n");
    // Window 1 leaves its tile, so the session asks for its frame again.
    let mut inventory = snapshot();
    inventory.windows[0].frame = off_plan_frame();
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.session.handle(Input::Tick).result.unwrap();
    // The clamp answers that request and the inventory shows the clamped
    // frame; an answer for another frame, or with no request out, is a late
    // one and explains nothing.
    inventory.windows[0].frame = rect(0, 0, 480, 800);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            WindowId::new(1),
            rect(0, 0, 500, 800),
            rect(0, 0, 480, 800),
            GeometryStatus::Clamped,
        )));
    fx.session.handle(Input::Tick).result.unwrap();

    let summary = summary(&fx.session);
    let listed: Vec<_> = summary
        .divergences
        .iter()
        .map(|row| row.divergence)
        .collect();
    assert_eq!(listed, fx.session.divergences());
    // The clamped window is explained, not divergent.
    assert!(
        summary
            .divergences
            .iter()
            .all(|row| row.divergence.window != WindowId::new(1)),
        "a settle outcome leaked into divergences: {:?}",
        summary.divergences
    );
    let clamped: Vec<_> = summary
        .geometry_outcomes
        .iter()
        .filter(|outcome| outcome.status == tessera_core::conciliation::SettleStatus::Clamped)
        .collect();
    assert_eq!(clamped.len(), 1, "{:?}", summary.geometry_outcomes);
    assert_eq!(
        summary.geometry_outcomes.len(),
        fx.session.geometry_outcomes().len()
    );
}

/// `float-small-windows` judges the size the window measured by itself, but the
/// state keeps the client size the backend reports now.
#[test]
fn the_state_keeps_the_live_client_size_while_the_natural_size_decides_floating() {
    let mut fx = fixture(CONFIG);
    fx.tick();
    let mut inventory = snapshot();
    inventory.windows[0] = window(1, SCREEN_A, rect(0, 0, 320, 240));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.tick();

    let state = fx.session.state();
    let observed = state.window(WindowId::new(1)).unwrap();
    assert_eq!(observed.client_size(), (320, 240));
    assert!(
        !observed.is_floating(),
        "tiled at 500x800 when first planned: not small by the geometry sent since"
    );
}
