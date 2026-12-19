// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Contract verification for live Xfwm4 `OperationTrace` across mutating facets:
//! geometry `request`, `maximize_window` / `unmaximize`, `focus`, `set_decorations`,
//! `set_window_sticky`, and hotkey `register` / `unregister`.
//!
//! Driving each mutating facet with an injected [`FakeClock`] records distinct,
//! monotonically ordered [`OperationId`]s with `Sent -> ... -> Final`
//! stages stamped at the exact [`FakeClock`] instants.

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use common::live_window::LiveWindow;
use common::wait_for_window_in_snapshot;
use tessera_backend::facets::Decorations;
use tessera_backend::operation::{Clock, OperationId, TraceStage};
use tessera_backend::{KeyBinding, KeyChord, Modifiers, OperationResult, ShortcutAction};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Rect;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_xfwm4_operation_traces_are_distinct_monotonic_and_clock_stamped() {
    // The shortcut inventory is read through xfconf-query, which needs the session bus of `all`.
    if !common::require_profile("operation_trace_live", &["all"]) {
        return;
    }
    let Some(_live) = common::live_or_unrun() else {
        return;
    };

    let clock = Arc::new(FakeClock::new());
    let session = tessera_backend_x11::open_traced_session(clock.clone())
        .expect("must open live traced session under the x11 test profile");
    let driver = session.driver();

    let fixture = LiveWindow::builder(b"tessera-op-trace-live").map();
    let window_id = fixture.id();
    wait_for_window_in_snapshot(driver, window_id);

    // Collect steps, advancing FakeClock distinctly before each mutating facet.
    // Stash the exact clock instant stamped for each facet dispatch.
    let mut expected_steps: Vec<(&'static str, std::time::Instant)> = Vec::new();

    // 1. Geometry request
    clock.advance(Duration::from_secs(10));
    let t_geom = clock.now();
    expected_steps.push(("geometry_request", t_geom));
    let geom_facet = driver.geometry_request().expect("geometry_request facet");
    geom_facet
        .request(
            window_id,
            Rect::new(160, 160, 320, 240).expect("valid rect"),
        )
        .expect("geometry request must succeed");

    // 2. Maximize
    clock.advance(Duration::from_secs(10));
    let t_max = clock.now();
    expected_steps.push(("maximize_window", t_max));
    let max_facet = driver.window_maximize().expect("window_maximize facet");
    max_facet
        .maximize_window(window_id)
        .expect("maximize_window must succeed");

    // 3. Unmaximize
    clock.advance(Duration::from_secs(10));
    let t_unmax = clock.now();
    expected_steps.push(("unmaximize", t_unmax));
    max_facet
        .unmaximize(window_id)
        .expect("unmaximize must succeed");

    // 4. Focus
    clock.advance(Duration::from_secs(10));
    let t_focus = clock.now();
    expected_steps.push(("focus", t_focus));
    let focus_facet = driver
        .window_focus_request()
        .expect("window_focus_request facet");
    focus_facet.focus(window_id).expect("focus must succeed");

    // 5. Decorations
    clock.advance(Duration::from_secs(10));
    let t_decor = clock.now();
    expected_steps.push(("set_decorations", t_decor));
    let decor_facet = driver.decorations().expect("decorations facet");
    decor_facet
        .set_decorations(window_id, Decorations::Hidden)
        .expect("set_decorations(Hidden) must succeed");

    // 6. Window sticky
    clock.advance(Duration::from_secs(10));
    let t_sticky = clock.now();
    expected_steps.push(("set_window_sticky", t_sticky));
    let sticky_facet = driver.window_sticky().expect("window_sticky facet");
    sticky_facet
        .set_window_sticky(window_id, true)
        .expect("set_window_sticky(true) must succeed");

    // 7. Global hotkey register (internally unregisters old first, yielding 2 op IDs)
    clock.advance(Duration::from_secs(10));
    let t_hotkey_reg = clock.now();
    let reg_facet = driver.hotkey_register().expect("hotkey_register facet");
    let chord = KeyChord {
        key: "F12".to_owned(),
        modifiers: Modifiers {
            super_key: true,
            ..Modifiers::default()
        },
    };
    let binding = KeyBinding {
        chord,
        action: ShortcutAction::CycleLayoutForward,
    };
    let pending = reg_facet
        .register(&[binding])
        .expect("hotkey register must succeed");
    assert!(
        matches!(pending, OperationResult::PendingConfirmation { .. }),
        "register must not wait for the inventory, got {pending:?}"
    );
    // The registration is confirmed by the tick. The clock must not move
    // before that, or the records of this operation would carry two instants.
    let confirmed_by = std::time::Instant::now() + common::DEADLINE;
    loop {
        let _ = driver.tick();
        if reg_facet
            .poll_reregister_keymap()
            .expect("poll succeeds")
            .is_some()
        {
            break;
        }
        assert!(
            std::time::Instant::now() < confirmed_by,
            "the registration was never confirmed"
        );
        std::thread::sleep(common::POLL);
    }

    // 8. Global hotkey unregister
    clock.advance(Duration::from_secs(10));
    let t_hotkey_unreg = clock.now();
    expected_steps.push(("unregister", t_hotkey_unreg));
    let unreg_facet = driver.hotkey_unregister().expect("hotkey_unregister facet");
    unreg_facet
        .unregister()
        .expect("hotkey unregister must succeed");

    // Extract all recorded traces
    let trace = session.operation_traces();
    let records = trace.records();
    assert!(
        !records.is_empty(),
        "session must have recorded trace records"
    );

    // Records land when an operation ends, so a nested operation (id 8) is
    // recorded before the one that contains it (id 7): order by id first.
    let mut op_ids: Vec<OperationId> = records.iter().map(|r| r.operation_id).collect();
    op_ids.sort();
    op_ids.dedup();

    // Ids are handed out at dispatch and FakeClock only moves forward between
    // ops, so a later id never carries an earlier stamp.
    let dispatched_at: Vec<_> = op_ids
        .iter()
        .map(|&id| trace.records_for(id).next().expect("op has records").at)
        .collect();
    assert!(
        dispatched_at.windows(2).all(|w| w[0] <= w[1]),
        "operation IDs must follow dispatch order: {op_ids:?} at {dispatched_at:?}"
    );

    common::assert_each_op_dispatched_then_finalized(
        &records
            .iter()
            .map(|r| (r.operation_id, r.stage))
            .collect::<Vec<_>>(),
        TraceStage::Sent,
        TraceStage::Final,
    );
    // Every OperationId has records, all stamped at the instant it ran.
    for &op_id in &op_ids {
        let op_records: Vec<_> = trace.records_for(op_id).collect();
        assert!(
            !op_records.is_empty(),
            "operation {op_id:?} must have at least one record"
        );

        // All records for this op must be stamped by the injected FakeClock
        // at the instant the op ran (FakeClock is only advanced between ops).
        let op_time = op_records.first().unwrap().at;
        for r in &op_records {
            assert_eq!(
                r.at, op_time,
                "operation {op_id:?} stage {:?} stamped at {:?}, expected {:?}",
                r.stage, r.at, op_time
            );
        }
    }

    // We executed:
    // 1. geometry_request (op 1)
    // 2. maximize_window (op 2)
    // 3. unmaximize (op 3)
    // 4. focus (op 4)
    // 5. set_decorations (op 5)
    // 6. set_window_sticky (op 6)
    // 7. register -> internally calls unregister first, so 2 ops (op 7: register, op 8: unregister inner)
    // 8. unregister (op 9)
    // Total operations = 9 distinct IDs.
    assert!(
        op_ids.len() >= 8,
        "must have recorded at least 8 distinct operations, got {}",
        op_ids.len()
    );

    // Match each expected instant to an operation's stamped time
    for (name, expected_instant) in expected_steps {
        let matched = op_ids.iter().any(|&op_id| {
            trace
                .records_for(op_id)
                .next()
                .map(|r| r.at == expected_instant)
                .unwrap_or(false)
        });
        assert!(
            matched,
            "facet {name} dispatched at {expected_instant:?} must have a corresponding trace record"
        );
    }
    // Also verify register's stamped instant matches
    let reg_matched = op_ids.iter().any(|&op_id| {
        trace
            .records_for(op_id)
            .next()
            .map(|r| r.at == t_hotkey_reg)
            .unwrap_or(false)
    });
    assert!(
        reg_matched,
        "register facet dispatched at {t_hotkey_reg:?} must have a corresponding trace record"
    );
}
