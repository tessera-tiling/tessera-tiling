// SPDX-License-Identifier: GPL-3.0-or-later
//! Invariants of frame conciliation:
//!
//! 1. Settle guard: intermediate geometry events arriving inside the settle
//!    window before convergence do not emit false divergence warnings.
//! 2. User suppression: a user-initiated drag (`WindowDragged`) or resize
//!    (`WindowResizedByMouse`) suppresses in-flight conciliation immediately
//!    without fighting the user's pointer.
//! 3. Localized divergence: an exhausted retry budget announces divergence
//!    once with localized HUD/diagnostic text in both `en` and `pt-BR`.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use std::time::Duration;

use tessera_app::wiring::preferences_model;
use tessera_backend::{BackendEvent, GeometryOutcome, GeometryStatus, WindowId};
use tessera_core::conciliation::RetryPolicy;
use tessera_core::conciliation::SettleStatus;
use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::HudMessage;
use tessera_ui::hud_text;
use tessera_ui::preferences::divergence_text;

const CONFIG: &str = "layouts:\n  - tall\n  - wide\nmouse-resizes-windows: true\n";

/// Window 4 appears with the class `TestApp`, the name its HUD notices carry.
fn named_window_four_appears(fx: &mut Fixture, frame: Rect) {
    name_window_test_app(fx, 4);
    window_four_appears(fx, frame);
}

/// Gives `window` the class `TestApp`, the name its HUD notices carry.
fn name_window_test_app(fx: &mut Fixture, window: u64) {
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(window),
        tessera_backend::facets::WindowMetadata {
            pid: None,
            own_process: tessera_core::observed::Observed::Known(false),
            title: "Test Application".into(),
            instance: "test-app".into(),
            class: "TestApp".into(),
            app_names: Vec::new(),
            parent: tessera_core::observed::ParentRelation::KnownNone,
            window_types: vec![],
            accepts_input: None,
            minimum_size: None,
            maximum_size: None,
        },
    );
}

fn not_placed_hud_count(fx: &mut Fixture, app: &str) -> usize {
    let text = hud_text(HudMessage::WindowNotPlaced { app }, fx.session.localizer());
    fx.take_feedback()
        .iter()
        .filter(|message| **message == text)
        .count()
}

// ---------------------------------------------------------------------------
// Invariant 1: Settle guard: intermediate events inside settle window
// ---------------------------------------------------------------------------

#[test]
fn intermediate_geometry_events_inside_settle_window_do_not_emit_false_divergences() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    name_window_test_app(&mut fx, 1);

    // Window 1 leaves its tile, triggering a geometry request
    let mut inventory = snapshot();
    let initial_divergence = off_plan_frame();
    inventory.windows[0].frame = initial_divergence;
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());

    // Initial tick: placement calculated and frame request emitted
    let first = fx.tick();
    assert_eq!(
        count(&first, "geometry:1:"),
        1,
        "expected initial geometry request: {first:?}"
    );

    // Settle guard invariant: the window manager clamps or settles the window at a
    // different frame inside the settle window.
    // The settle outcome arrives (e.g. Clamped) explaining the difference.
    // The outcome accounts for the window:
    // "A settle record that 'explains' the difference but is treated as divergence.
    //  If Clamped / Rejected / Suppressed is recorded, the window is accounted for,
    //  not divergent; otherwise converged() never becomes true."
    let requested = rect(0, 0, 500, 800);
    let clamped = rect(0, 0, 480, 800);

    // Simulate intermediate geometry events arriving inside the settle window
    // with the clamped explanation
    inventory.windows[0].frame = clamped;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            WindowId::new(1),
            requested,
            clamped,
            GeometryStatus::Clamped,
        )));

    clock.advance(Duration::from_millis(50));
    let tick_output = fx.tick();

    // The intermediate clamped state inside the settle window is accounted for,
    // NOT treated as a false divergence:
    assert_eq!(
        divergence_of(&fx, 1),
        None,
        "clamped settle outcome was falsely treated as divergence"
    );
    assert_eq!(
        not_placed_hud_count(&mut fx, "TestApp"),
        0,
        "false divergence warning emitted on HUD"
    );
    // Must not spam further geometry requests
    assert_eq!(
        count(&tick_output, "geometry:1:"),
        0,
        "clamped settle outcome re-requested prematurely: {tick_output:?}"
    );

    // The diagnostic summary accounts for the window in geometry_outcomes (explained),
    // not in divergences
    let summary = preferences_model(&fx.session)
        .debug
        .diagnostic_summary
        .expect("diagnostic summary present");

    assert!(
        summary
            .divergences
            .iter()
            .all(|row| row.divergence.window != WindowId::new(1)),
        "settle outcome leaked into divergences: {:?}",
        summary.divergences
    );

    let clamped_outcomes: Vec<_> = summary
        .geometry_outcomes
        .iter()
        .filter(|outcome| {
            outcome.window == WindowId::new(1) && outcome.status == SettleStatus::Clamped
        })
        .collect();
    assert_eq!(
        clamped_outcomes.len(),
        1,
        "clamped outcome was not recorded: {:?}",
        summary.geometry_outcomes
    );

    // Convergence holds: the window remains accounted for on subsequent ticks
    // within the settle window
    for _ in 0..4 {
        clock.advance(Duration::from_millis(100));
        let tick = fx.tick();
        assert_eq!(count(&tick, "geometry:1:"), 0);
        assert_eq!(divergence_of(&fx, 1), None);
        assert_eq!(not_placed_hud_count(&mut fx, "TestApp"), 0);
    }
}

// ---------------------------------------------------------------------------
// Invariant 2: User-initiated drag or resize suppresses in-flight conciliation
// ---------------------------------------------------------------------------

#[test]
fn user_drag_and_resize_suppress_inflight_conciliation_immediately() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    *fx.shared.apply_frames.lock().unwrap() = true;

    // Window 1 is initially tiled at (0, 0, 500, 800)
    let window_id = WindowId::new(1);

    // Case A: User initiates pointer drag (WindowDragged)
    let dragged_frame = rect(120, 80, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = dragged_frame;
    inventory.windows[0].client = dragged_frame;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);

    // Backend holds window under drag
    fx.shared.held.lock().unwrap().insert(window_id);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDragged {
            window: window_id,
            frame: dragged_frame,
        });

    let drag_tick = fx.tick();
    // Invariant: no frame requests sent to fight user pointer
    assert_eq!(
        count(&drag_tick, "geometry:1:"),
        0,
        "drag generated fighting geometry request: {drag_tick:?}"
    );
    assert_eq!(
        count(&drag_tick, "swallowed:1"),
        0,
        "drag sent an async request that fights the pointer: {drag_tick:?}"
    );
    // Invariant: no divergence recorded while held by drag
    assert_eq!(
        divergence_of(&fx, 1),
        None,
        "divergence emitted during active drag"
    );
    // Invariant: window is not in pending while held
    assert!(
        !fx.session
            .last_reconciliation()
            .pending
            .contains(&window_id),
        "held window must not be reported as pending in reconciliation"
    );

    // Advance clock past settle window multiple times: conciliation stays suppressed
    for _ in 0..4 {
        clock.advance(RetryPolicy::default().settle_timeout);
        let during = fx.tick();
        assert_eq!(
            count(&during, "geometry:1:"),
            0,
            "drag conciliation leaked during hold: {during:?}"
        );
        assert_eq!(divergence_of(&fx, 1), None);
        assert!(
            !fx.session
                .last_reconciliation()
                .pending
                .contains(&window_id)
        );
    }

    // Release drag (dropped back on same tile)
    fx.shared.held.lock().unwrap().clear();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window: window_id,
            target: tessera_backend::DropTarget::Position { x: 50, y: 50 },
        });

    // Case B: User initiates mouse resize (WindowResizedByMouse)
    let resized_frame = rect(0, 0, 650, 750);
    let mut inventory2 = snapshot();
    inventory2.windows[0].frame = resized_frame;
    inventory2.windows[0].client = resized_frame;
    *fx.shared.inventory.lock().unwrap() = Some(inventory2);

    fx.shared.held.lock().unwrap().insert(window_id);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowResizedByMouse {
            window: window_id,
            frame: resized_frame,
        });

    let resize_tick = fx.tick();
    assert_eq!(
        count(&resize_tick, "geometry:1:"),
        0,
        "mouse resize generated fighting request: {resize_tick:?}"
    );
    assert_eq!(
        count(&resize_tick, "swallowed:1"),
        0,
        "mouse resize sent an async request that fights the pointer: {resize_tick:?}"
    );
    assert_eq!(
        divergence_of(&fx, 1),
        None,
        "divergence emitted during mouse resize"
    );
    assert!(
        !fx.session
            .last_reconciliation()
            .pending
            .contains(&window_id),
        "held resize window must not be reported as pending"
    );

    for _ in 0..4 {
        clock.advance(RetryPolicy::default().settle_timeout);
        let during = fx.tick();
        assert_eq!(
            count(&during, "geometry:1:"),
            0,
            "mouse resize conciliation leaked during hold: {during:?}"
        );
        assert_eq!(divergence_of(&fx, 1), None);
        assert!(
            !fx.session
                .last_reconciliation()
                .pending
                .contains(&window_id)
        );
    }

    // Release resize
    fx.shared.held.lock().unwrap().clear();
}

// ---------------------------------------------------------------------------
// Invariant 3: Exhausted retry budget announces divergence once with localized text
// ---------------------------------------------------------------------------

#[test]
fn exhausted_retry_budget_announces_divergence_once_with_localized_text_en_and_pt_br() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    // WM refuses all geometry requests: answers Applied but leaves window stuck
    let stuck_frame = rect(20, 20, 600, 600);
    named_window_four_appears(&mut fx, stuck_frame);

    // Exhaust retry budget
    let mut give_up_tick = None;
    for tick in 0..5 {
        fx.tick();
        let is_exhausted = fx
            .session
            .divergences()
            .iter()
            .any(|d| d.window == WindowId::new(4) && d.exhausted);
        if is_exhausted {
            give_up_tick = Some(tick);
            break;
        }
        clock.advance(RetryPolicy::default().settle_timeout + Duration::from_millis(50));
    }
    assert!(
        give_up_tick.is_some(),
        "order was never given up within budget"
    );

    // Invariant: HUD announces exactly once upon give-up
    assert_eq!(
        not_placed_hud_count(&mut fx, "TestApp"),
        1,
        "HUD must announce give-up exactly once"
    );

    // Check localized divergence diagnostics in both en and pt-BR, as
    // reported at the give-up
    let summary = preferences_model(&fx.session)
        .debug
        .diagnostic_summary
        .expect("diagnostic summary present");

    let divergence_row = summary
        .divergences
        .iter()
        .find(|d| d.divergence.window == WindowId::new(4) && d.divergence.exhausted)
        .expect("exhausted divergence row for window 4");

    // Subsequent ticks (the order re-arms once, then goes quiet) must not repeat the HUD announcement
    for _ in 0..5 {
        clock.advance(Duration::from_secs(1));
        fx.tick();
        assert_eq!(
            not_placed_hud_count(&mut fx, "TestApp"),
            0,
            "HUD repeated give-up announcement on subsequent tick"
        );
    }

    let localizer_en = Localizer::with_locale("en");
    let localizer_pt = Localizer::with_locale("pt-BR");

    let text_en = divergence_text(divergence_row, &localizer_en);
    let text_pt = divergence_text(divergence_row, &localizer_pt);

    // The catalog owns wording; this test checks locale choice and window identity.
    assert!(
        text_en.contains("TestApp"),
        "EN text missing window identity: {text_en}"
    );
    assert!(
        text_pt.contains("TestApp"),
        "PT text missing window identity: {text_pt}"
    );
    assert_ne!(text_en, text_pt, "divergence text must follow locale");

    let hud_msg = HudMessage::WindowNotPlaced { app: "TestApp" };
    let hud_en = hud_text(hud_msg, &localizer_en);
    let hud_pt = hud_text(hud_msg, &localizer_pt);
    assert!(
        hud_en.contains("TestApp"),
        "EN HUD text missing window identity: {hud_en}"
    );
    assert!(
        hud_pt.contains("TestApp"),
        "PT HUD text missing window identity: {hud_pt}"
    );
    assert_ne!(hud_en, hud_pt, "HUD text must follow locale");
}
