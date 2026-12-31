// SPDX-License-Identifier: GPL-3.0-or-later
//! A full relayout → correction → settle → give-up cycle of a real
//! `App` leaves structured `tracing` fields in the host log, so a report
//! of an odd layout can be traced with `RUST_LOG=tessera_app=debug`:
//!
//! * the relayout trigger (why a re-tile ran);
//! * the frame plan per `OutputId`;
//! * the correction sent, with its frame;
//! * the give-up, flagged `exhausted=true`.
//!
//! Fields are typed; no `Debug`-formatted blob is logged.

#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::*;

use std::time::Duration;

use tessera_backend::{BackendEvent, GeometryStatus, WindowId, timing::SETTLE_TIMEOUT};
use tessera_core::geometry::Rect;

const CONFIG: &str = "layouts:\n  - tall\n  - wide\nmouse-resizes-windows: true\n";

/// Window 4 appears on output A at `frame` and the WM never moves it.
fn window_four_stuck(fx: &mut Fixture, frame: Rect) {
    let mut inventory = snapshot();
    inventory.windows[1].frame = rect(500, 0, 500, 400);
    inventory.windows[1].client = rect(500, 0, 500, 400);
    inventory.windows.push(window(4, SCREEN_A, frame));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
}

/// Runs `cycle` under a debug-level capture and returns the host log.
fn capture(cycle: impl FnOnce()) -> String {
    capture_logs("debug", cycle).1
}

/// Runs the cycle of a loaded session until the order is given up, under a debug-level capture.
fn captured_cycle() -> String {
    let mut fx = fixture(CONFIG);
    // Window 4 returns to its own frame after each request, so its order is given up.
    fx.every_window_goes_back();
    capture(|| {
        let clock = fx.manual_clock();
        window_four_stuck(&mut fx, rect(20, 20, 600, 600));
        let mut gave_up = false;
        for _ in 0..8 {
            fx.tick();
            gave_up = fx
                .session
                .divergences()
                .iter()
                .any(|d| d.window == WindowId::new(4) && d.exhausted);
            if gave_up {
                break;
            }
            clock.advance(SETTLE_TIMEOUT + Duration::from_millis(50));
        }
        assert!(gave_up, "the order was never given up within the budget");
    })
}

/// Window 4 answers its first frame request with `status`; returns the host log.
fn captured_answer(status: GeometryStatus) -> String {
    capture(|| {
        let mut fx = fixture(CONFIG);
        fx.shared
            .geometry_answers
            .lock()
            .unwrap()
            .insert(WindowId::new(4), status);
        window_four_stuck(&mut fx, rect(20, 20, 600, 600));
        fx.tick();
    })
}

#[test]
fn a_relayout_cycle_logs_structured_trigger_plan_correction_and_give_up() {
    let log = captured_cycle();

    let trigger = log
        .lines()
        .find(|line| line.contains("relayout="))
        .unwrap_or_else(|| panic!("no relayout trigger event in:\n{log}"));
    assert!(!trigger.contains("Rect {"), "{trigger}");
    assert!(
        trigger.contains("relayout=\"window-topology\""),
        "{trigger}"
    );
    assert!(!log.contains("relayout=\"owed\""), "{log}");

    let plan = log
        .lines()
        .find(|line| line.contains("output=") && line.contains("planned="))
        .unwrap_or_else(|| panic!("no per-output frame plan event in:\n{log}"));
    assert!(plan.contains("window="), "{plan}");
    assert!(
        !plan.contains("Rect {") && !plan.contains("OutputId("),
        "plan fields must be typed, not Debug blobs: {plan}"
    );

    assert!(
        log.lines()
            .any(|line| line.contains("correction=\"request-frame\"") && line.contains("frame=")),
        "no correction event in:\n{log}"
    );

    let give_up = log
        .lines()
        .find(|line| line.contains("exhausted=true"))
        .unwrap_or_else(|| panic!("no give-up event flagged exhausted=true in:\n{log}"));
    assert!(give_up.contains("window=4"), "{give_up}");
    assert!(give_up.contains("attempts="), "{give_up}");
}

#[test]
fn a_synchronous_answer_logs_its_settle_status() {
    for status in [GeometryStatus::Clamped, GeometryStatus::Rejected] {
        let log = captured_answer(status);
        let settle = log
            .lines()
            .find(|line| line.contains(&format!("status={status:?}")))
            .unwrap_or_else(|| panic!("no settle event for {status:?} in:\n{log}"));
        assert!(settle.contains("window=4"), "{settle}");
    }
}

#[test]
fn a_workspace_layout_switch_logs_its_relayout_cause() {
    let log = capture(|| {
        let mut fx = fixture(CONFIG);
        let workspace = fx.session.state().workspace;
        fx.handle(tessera_app::wiring::Input::Command(
            tessera_core::Command::SetWorkspaceLayout {
                workspace,
                layout: tessera_core::layout::LayoutId::Wide,
            },
        ))
        .map(drop)
        .unwrap();
        execute_confirmed(
            &mut fx.session,
            &fx.shared,
            tessera_core::Command::SelectWorkspace(tessera_core::WorkspaceId::new(1)),
        );
    });

    let layout = log
        .lines()
        .find(|line| line.contains("relayout=\"workspace-layout\""))
        .unwrap_or_else(|| panic!("no workspace-layout relayout event in:\n{log}"));
    assert!(layout.contains("output="), "{layout}");
    assert!(
        log.lines()
            .any(|line| line.contains("relayout=\"workspace-changed\"")),
        "no workspace-changed relayout event in:\n{log}"
    );
}

#[test]
fn a_two_output_relayout_logs_one_plan_per_output() {
    let log = capture(|| {
        let mut fx = fixture(CONFIG);
        let mut inventory = snapshot();
        inventory
            .windows
            .push(window(4, SCREEN_B, rect(1000, 0, 1000, 400)));
        *fx.shared.inventory.lock().unwrap() = Some(inventory);
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowAppeared(WindowId::new(4)));
        fx.tick();
    });

    // Core output ids are assigned by the app, not the backend fixture ids, so
    // read each window's output from its own plan line.
    let output_of = |window: &str| -> String {
        let line = log
            .lines()
            .find(|line| line.contains("planned=") && line.contains(&format!("window={window} ")))
            .unwrap_or_else(|| panic!("no plan for window {window}:\n{log}"));
        line.split("output=")
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .expect("plan line carries an output")
            .to_string()
    };
    let (first, second) = (output_of("1"), output_of("4"));
    assert_ne!(first, second, "both windows planned on one output:\n{log}");

    for output in [&first, &second] {
        assert!(
            log.lines()
                .any(|line| line.contains(&format!("output={output} "))
                    && line.contains("relayout=")),
            "no relayout event for output {output}:\n{log}"
        );
    }

    let plan = |output: &str| -> Vec<&str> {
        log.lines()
            .filter(|line| line.contains(&format!("output={output} ")) && line.contains("planned="))
            .collect()
    };
    let on_first = plan(first.as_str());
    let on_second = plan(second.as_str());
    assert!(
        on_first.iter().any(|line| line.contains("window=1 ")),
        "{log}"
    );
    assert!(
        on_second.iter().any(|line| line.contains("window=4 ")),
        "{log}"
    );
    assert!(
        on_first.iter().all(|line| !line.contains("window=4 ")),
        "window 4 planned on output {first}:\n{log}"
    );
    assert!(
        on_second.iter().all(|line| !line.contains("window=1 ")),
        "window 1 planned on output {second}:\n{log}"
    );
    for line in on_first.iter().chain(on_second.iter()) {
        assert!(
            !line.contains("Rect {") && !line.contains("OutputId("),
            "{line}"
        );
    }
}
