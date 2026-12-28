// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use std::time::Duration;
use tessera_core::conciliation::RetryPolicy;

use tessera_app::wiring::{Clock, preferences_model};
use tessera_backend::timing::DEFAULT_CONFIRMATION_TIMEOUT;
use tessera_backend::{BackendEvent, DropTarget, GeometryStatus, WindowId};
use tessera_core::WorkspaceId;
use tessera_core::WorkspaceId as BackendWorkspaceId;
use tessera_core::commands::Command;
use tessera_core::conciliation::{
    Correction, Divergence, DivergenceKind, SettleOutcome, SettleStatus,
};
use tessera_core::geometry::Rect;

#[test]
fn a_frame_that_the_backend_clamps_becomes_a_recorded_divergence() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-hud-warning: true\n");
    // Window 1 leaves its tile, so the session asks for its frame again.
    let mut inventory = snapshot();
    inventory.windows[0].frame = off_plan_frame();
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.session.handle(Input::Tick).result.unwrap();
    // The clamp answers that request, and the inventory shows the window
    // where the window manager left it: an answer for another frame, or with
    // no request out, is a late one and explains nothing.
    inventory.windows[0].frame = rect(0, 0, 480, 800);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(clamped(1, rect(0, 0, 500, 800), rect(0, 0, 480, 800)));
    fx.session.handle(Input::Tick).result.unwrap();
    let summary = preferences_model(&fx.session)
        .debug
        .diagnostic_summary
        .unwrap();
    let clamped = summary
        .geometry_outcomes
        .iter()
        .filter(|outcome| outcome.status == SettleStatus::Clamped)
        .collect::<Vec<_>>();
    assert_eq!(clamped.len(), 1, "{:?}", summary.geometry_outcomes);
    assert_eq!(
        clamped[0],
        &SettleOutcome {
            window: WindowId::new(1),
            requested: rect(0, 0, 500, 800),
            effective: rect(0, 0, 480, 800),
            status: SettleStatus::Clamped,
        }
    );
}

/// Snapshot shows every desired frame; the tick carries no frame
/// confirmation, only a relayout trigger.
fn retile_with_inventory_matching_plan(match_plan: bool) -> Vec<String> {
    let mut inventory = snapshot();
    inventory.windows.truncate(1);
    let mut fx = fixture_with("layouts:\n  - tall\n  - wide\n", Some(inventory.clone()));
    let output = *fx.session.state().work_areas().keys().next().unwrap();
    let placements = fx.session.state().placements_for_output(output).unwrap();
    for placement in placements {
        if let Some(window) = inventory
            .windows
            .iter_mut()
            .find(|window| window.window == placement.window)
        {
            let frame = if match_plan {
                placement.frame
            } else {
                off_plan_frame()
            };
            window.frame = frame;
            window.client = frame;
        }
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared.take();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take()
}

#[test]
fn a_retile_whose_frames_are_already_observed_sends_no_frame_request() {
    let sent = retile_with_inventory_matching_plan(true);
    assert!(
        !sent.iter().any(|line| line.starts_with("geometry:")),
        "{sent:?}"
    );
}

#[test]
fn a_retile_whose_observed_frame_differs_sends_one_frame_request() {
    let sent = retile_with_inventory_matching_plan(false);
    let requests = sent
        .iter()
        .filter(|line| line.starts_with("geometry:"))
        .count();
    assert_eq!(requests, 1, "{sent:?}");
}

#[test]
fn identical_placements_are_not_resubmitted_on_the_next_tick() {
    let mut inventory = snapshot();
    inventory.windows.truncate(1);
    let mut fx = fixture_with("layouts:\n  - tall\n  - wide\n", Some(inventory.clone()));
    let placements = fx
        .session
        .state()
        .placements_for_output(
            fx.session
                .state()
                .work_areas()
                .keys()
                .next()
                .copied()
                .unwrap(),
        )
        .unwrap();
    let expected_frame = placements
        .iter()
        .find(|placement| placement.window == WindowId::new(1))
        .unwrap()
        .frame;
    for placement in placements {
        if let Some(window) = inventory
            .windows
            .iter_mut()
            .find(|window| window.window == placement.window)
        {
            window.frame = placement.frame;
            window.client = placement.frame;
        }
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared.take();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowFrameChanged {
            window: WindowId::new(1),
            frame: expected_frame,
        });
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        !fx.shared
            .take()
            .iter()
            .any(|line| line.starts_with("geometry:"))
    );
}

#[test]
fn a_floating_window_the_user_moves_stays_converged() {
    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleFloat))
        .map(drop)
        .unwrap();
    let mut inventory = snapshot();
    // The window manager applied the tile the remaining windows got.
    for window in &mut inventory.windows {
        let tiled = fx.session.state().window(window.window).unwrap();
        if let Some(placement) = fx
            .session
            .state()
            .placements_for_output(tiled.output())
            .unwrap()
            .into_iter()
            .find(|placement| placement.window == window.window)
        {
            window.frame = placement.frame;
            window.client = placement.frame;
        }
    }
    inventory.windows[0].frame = rect(700, 300, 500, 400);
    inventory.windows[0].client = inventory.windows[0].frame;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowFrameChanged {
            window: WindowId::new(1),
            frame: rect(700, 300, 500, 400),
        });
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.session.divergences().is_empty());
}

#[test]
fn switching_workspace_does_not_carry_divergences_across_scopes() {
    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectWorkspace(WorkspaceId::new(1)),
    ))
    .map(drop)
    .unwrap();
    let mut inventory = snapshot();
    inventory.workspace = BackendWorkspaceId::new(1);
    for window in &mut inventory.windows {
        window.membership = BackendWorkspaceId::new(1).into();
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WorkspaceChanged(BackendWorkspaceId::new(1)));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.session.divergences().is_empty());
}

#[test]
fn an_over_limit_window_is_overflow_not_tiled() {
    // Window 1 already fills output A, the tile the limit leaves it.
    let mut inventory = snapshot();
    inventory.windows[0].frame = rect(0, 0, 1000, 800);
    inventory.windows[0].client = inventory.windows[0].frame;
    let fx = fixture_with(
        "layouts:\n  - tall\n  - wide\nwindow-max-count: 1\n",
        Some(inventory),
    );
    // Window 1 sits on its tile. Window 2 is over the limit: its iconify
    // order went out with the first reconciliation, and the inventory does
    // not show it done yet; it has no frame order.
    assert_eq!(
        fx.session.divergences(),
        vec![Divergence {
            window: WindowId::new(2),
            kind: DivergenceKind::StillMapped,
            attempts: 1,
            exhausted: false,
        }]
    );
    assert!(fx.session.state().windows.contains_key(&WindowId::new(2)));
    let output = *fx.session.state().work_areas().keys().next().unwrap();
    let placements = fx.session.state().placements_for_output(output).unwrap();
    assert_eq!(placements.len(), 1);
    assert!(
        !placements
            .iter()
            .any(|placement| placement.window == WindowId::new(2))
    );
}

#[test]
fn a_new_tiled_window_keeps_its_intent_when_another_output_is_visited() {
    let mut fx = fixture(CONFIG);
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, rect(20, 20, 500, 800)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        fx.shared
            .take()
            .iter()
            .any(|line| line.starts_with("geometry:4:"))
    );
    // The next inventory still has the old frame: it contradicts the
    // synchronous mock acknowledgment, for the exact plan actually sent.
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.session.divergences().iter().any(|divergence| {
        divergence.window == WindowId::new(4)
            && matches!(divergence.kind, DivergenceKind::FrameMismatch { .. })
    }));
}

/// Whether the session floats `window`, as the last observation judged it.
fn floating(fx: &Fixture, window: u64) -> bool {
    fx.session
        .state()
        .window(WindowId::new(window))
        .expect("the session knows the window")
        .is_floating()
}

#[test]
fn a_frame_the_backend_ignores_is_requested_again_then_reported() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    let stuck = rect(20, 20, 600, 600);
    window_four_appears(&mut fx, stuck);

    let first = fx.tick();
    assert_eq!(count(&first, "geometry:4:"), 1, "{first:?}");
    let planned = requested_frame(&fx, 4);
    // The fake answered `Applied`, but the next inventory still shows the
    // window where it was: the request is sent again at once.
    let second = fx.tick();
    assert_eq!(count(&second, "geometry:4:"), 1, "{second:?}");

    let third = fx.tick();
    assert_eq!(count(&third, "geometry:4:"), 0, "{third:?}");
    assert_eq!(
        divergence_of(&fx, 4),
        Some(Divergence {
            window: WindowId::new(4),
            kind: DivergenceKind::FrameMismatch {
                requested: planned,
                observed: stuck,
            },
            attempts: 2,
            exhausted: true,
        })
    );
    // The give-up rests for a cooldown (four settle timeouts), reported all
    // the while, and then the frame is requested again.
    for tick in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout);
        let log = fx.tick();
        assert_eq!(count(&log, "geometry:4:"), 0, "tick {tick}: {log:?}");
        assert!(divergence_of(&fx, 4).is_some_and(|divergence| divergence.exhausted));
    }
    clock.advance(RetryPolicy::default().settle_timeout);
    let log = fx.tick();
    assert_eq!(count(&log, "geometry:4:"), 1, "{log:?}");
}

/// The last frame the fake was asked for `window` in `log`, from its
/// `geometry:<window>:<x>,<y>,<w>x<h>` lines.
fn last_requested(log: &[String], window: u64) -> Rect {
    log.iter()
        .filter_map(|line| line.strip_prefix(&format!("geometry:{window}:")))
        .next_back()
        .and_then(|geometry| {
            let (x, rest) = geometry.split_once(',')?;
            let (y, size) = rest.split_once(',')?;
            let (width, height) = size.split_once('x')?;
            Some(rect(
                x.parse().ok()?,
                y.parse().ok()?,
                width.parse().ok()?,
                height.parse().ok()?,
            ))
        })
        .expect("the fake was asked for a frame for the window")
}

/// Window 4 appears off its tile and the fake answers every request for it
/// with `status`. The first tick asks for `first_tick_requests` frames: the
/// planned one, and, for a clamp, once more after the clamp taught the
/// floor and the output was re-tiled with it (a different frame, not a
/// retry). From then on the answer explains the frame the window manager
/// left the window at: nothing is requested again.
fn answered_once(status: GeometryStatus, first_tick_requests: usize) {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    fx.shared
        .geometry_answers
        .lock()
        .unwrap()
        .insert(WindowId::new(4), status);
    // The fake applies the frames it answers: the neighbours a clamp
    // re-tiles move, instead of staying at stale frames of the same origin
    // that would be given up on and taught as floors.
    *fx.shared.apply_frames.lock().unwrap() = true;
    let before = rect(20, 20, 600, 600);
    window_four_appears(&mut fx, before);

    let first = fx.tick();
    assert_eq!(
        count(&first, "geometry:4:"),
        first_tick_requests,
        "{first:?}"
    );
    let requested = last_requested(&first, 4);
    // The window manager leaves the window at the frame it answered.
    let effective = answered_frame(status, requested, Some(before));
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let info = inventory
            .get_or_insert_with(snapshot)
            .windows
            .iter_mut()
            .find(|info| info.window == WindowId::new(4))
            .expect("window 4 is in the inventory");
        info.frame = effective;
        info.client = effective;
    }

    for tick in 0..6 {
        let log = fx.tick();
        assert_eq!(count(&log, "geometry:4:"), 0, "tick {tick}: {log:?}");
        let reconciliation = fx.session.last_reconciliation();
        assert_eq!(
            reconciliation
                .explained
                .iter()
                .filter(|outcome| outcome.window.raw() == 4)
                .copied()
                .collect::<Vec<_>>(),
            vec![SettleOutcome {
                window: WindowId::new(4),
                requested,
                effective,
                status: match status {
                    GeometryStatus::Clamped => SettleStatus::Clamped,
                    GeometryStatus::Rejected => SettleStatus::Rejected,
                    other => panic!("not an explaining answer: {other:?}"),
                },
            }],
            "tick {tick}"
        );
        assert_eq!(divergence_of(&fx, 4), None, "tick {tick}");
        assert!(!reconciliation.pending.contains(&WindowId::new(4)));
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }
}

#[test]
fn a_changing_clamp_does_not_teach_a_limit_or_spend_unbounded_requests() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    let window = WindowId::new(4);
    fx.shared
        .geometry_answers
        .lock()
        .unwrap()
        .insert(window, GeometryStatus::Clamped);
    *fx.shared.apply_frames.lock().unwrap() = true;
    window_four_appears(&mut fx, rect(20, 20, 600, 600));
    assert_eq!(count(&fx.tick(), "geometry:4:"), 1);
    let mut probes = 0;
    for _ in 0..6 {
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        probes += count(&fx.tick(), "geometry:4:");
    }
    assert_eq!(probes, 2);
    assert!(fx.session.state().minimum_floor(window).is_unknown());
    assert_eq!(count(&fx.tick(), "geometry:4:"), 0);
}

#[test]
fn a_rejected_frame_is_requested_once_and_not_retried() {
    answered_once(GeometryStatus::Rejected, 1);
}

/// A terminal that snaps its size to a character grid answers
/// a 941 px request with 937 px. Record the slack on `learned_minimum`
/// and report it as an explained `Clamped`: nothing is
/// learned (the grain is unknown), the order is not requested again, the
/// conciliator does not diverge, and the diagnostics keep reporting it on
/// every later tick, so the gap is never silent.
#[test]
fn a_clamp_to_less_is_a_reported_slack_and_teaches_no_minimum() {
    // The default `float-small-windows` stays on: the window's natural client
    // size (600x600, seen before Tessera tiled it) is what the rule judges, so
    // the clamp to 496 px wide must not float a window Tessera tiled.
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    window_four_appears(&mut fx, rect(20, 20, 600, 600));

    let first = fx.tick();
    assert_eq!(count(&first, "geometry:4:"), 1, "{first:?}");
    let requested = requested_frame(&fx, 4);
    let effective = rect(
        requested.x(),
        requested.y(),
        requested.width() - 4,
        requested.height(),
    );
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let info = inventory
            .get_or_insert_with(snapshot)
            .windows
            .iter_mut()
            .find(|info| info.window == WindowId::new(4))
            .expect("window 4 is in the inventory");
        info.frame = effective;
        info.client = effective;
    }
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(clamped(4, requested, effective));

    for tick in 0..6 {
        let log = fx.tick();
        assert_eq!(count(&log, "geometry:4:"), 0, "tick {tick}: {log:?}");
        assert_eq!(
            fx.session.state().learned_minimum(WindowId::new(4)),
            None,
            "tick {tick}: a smaller frame is no minimum"
        );
        assert_eq!(divergence_of(&fx, 4), None, "tick {tick}");
        let summary = preferences_model(&fx.session)
            .debug
            .diagnostic_summary
            .unwrap();
        assert!(
            summary.geometry_outcomes.contains(&SettleOutcome {
                window: WindowId::new(4),
                requested,
                effective,
                status: SettleStatus::Clamped,
            }),
            "tick {tick}: the slack is not reported: {:?}",
            summary.geometry_outcomes
        );
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }
}

/// A client that maps small and then grows by itself (a splash screen) is
/// judged by its size while Tessera owns no frame for it: once it is big
/// enough it tiles, instead of keeping the verdict of its first sight.
#[test]
fn a_small_window_that_grows_by_itself_is_tiled() {
    let mut fx = fixture(CONFIG);
    window_four_appears(&mut fx, rect(20, 20, 300, 200));
    fx.tick();
    assert!(
        fx.session
            .state()
            .window(WindowId::new(4))
            .unwrap()
            .is_floating(),
        "a 300x200 window floats while it is small"
    );

    let grown = rect(20, 20, 900, 600);
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let info = inventory
            .get_or_insert_with(snapshot)
            .windows
            .iter_mut()
            .find(|info| info.window == WindowId::new(4))
            .expect("window 4 is in the inventory");
        info.frame = grown;
        info.client = grown;
    }
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowFrameChanged {
            window: WindowId::new(4),
            frame: grown,
        });
    fx.tick();
    assert!(
        !fx.session
            .state()
            .window(WindowId::new(4))
            .unwrap()
            .is_floating(),
        "the grown window is judged by its new size and tiles"
    );
}

/// A window Tessera tiled stays tiled when the backend takes it out of the
/// inventory and brings it back (a Windows desktop switch cloaks and
/// uncloaks the windows of the other desktop). It returns at the frame
/// Tessera left it at, under the threshold: that is not the size it has on
/// its own, which the session kept.
#[test]
fn a_tiled_window_that_leaves_the_inventory_and_returns_is_still_tiled() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    let tiled = window_four_appears(&mut fx, rect(20, 20, 600, 600));
    fx.tick();
    let tile = requested_frame(&fx, 4);
    assert!(!floating(&fx, 4), "a 600x600 window tiles");
    clock.advance(RetryPolicy::default().settle_timeout * 2);

    let mut away = tiled.clone();
    away.windows.retain(|info| info.window != WindowId::new(4));
    *fx.shared.inventory.lock().unwrap() = Some(away);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(WindowId::new(4)));
    fx.tick();
    assert!(
        fx.session.state().window(WindowId::new(4)).is_none(),
        "the inventory no longer shows the window"
    );
    clock.advance(RetryPolicy::default().settle_timeout * 2);

    let narrow = rect(tile.x(), tile.y(), tile.width() - 4, tile.height());
    let mut back = tiled;
    let info = back
        .windows
        .iter_mut()
        .find(|info| info.window == WindowId::new(4))
        .expect("window 4 is in the inventory");
    info.frame = narrow;
    info.client = narrow;
    *fx.shared.inventory.lock().unwrap() = Some(back);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    let log = fx.tick();
    assert!(
        !floating(&fx, 4),
        "the window returns at {narrow:?}, under the threshold, and tiles"
    );
    assert_eq!(count(&log, "geometry:4:"), 1, "{log:?}");
}

#[test]
fn a_floating_window_moved_by_the_user_is_never_corrected() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleFloat))
        .map(drop)
        .unwrap();
    fx.shared.take();

    let mut inventory = snapshot();
    let mut sent = Vec::new();
    for frame in [rect(700, 300, 500, 400), rect(640, 260, 500, 400)] {
        inventory.windows[0].frame = frame;
        inventory.windows[0].client = frame;
        *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowFrameChanged {
                window: WindowId::new(1),
                frame,
            });
        sent.extend(fx.tick());
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        sent.extend(fx.tick());
        assert_eq!(divergence_of(&fx, 1), None);
    }
    assert_eq!(count(&sent, "geometry:1:"), 0, "{sent:?}");
}

#[test]
fn a_tiled_window_held_by_a_drag_is_not_corrected_until_the_drop() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    let tiled = fx
        .session
        .state()
        .window(WindowId::new(1))
        .unwrap()
        .observed
        .frame;
    assert_eq!(tiled, Some(rect(0, 0, 500, 800)));

    let dragged = rect(300, 200, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = dragged;
    inventory.windows[0].client = dragged;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    // The backend holds the window from the drag's first move to the drop.
    fx.shared.held.lock().unwrap().insert(WindowId::new(1));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDragged {
            window: WindowId::new(1),
            frame: dragged,
        });
    let (mut during, trace) = capture_logs("tessera_app=debug", || fx.tick());
    assert!(
        trace.contains("event=\"WindowDragged\""),
        "live drag reaches the app's debug trace: {trace}"
    );
    assert!(trace.contains("window=WindowId(1)"), "{trace}");
    assert!(
        trace.contains("frame=Rect { x: 300, y: 200, width: 500, height: 800 }"),
        "{trace}"
    );
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .observed
            .frame,
        Some(dragged),
        "live observation follows the drag without snapping back"
    );
    for _ in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        during.extend(fx.tick());
        assert_eq!(divergence_of(&fx, 1), None);
    }
    assert_eq!(count(&during, "geometry:1:"), 0, "{during:?}");

    // Released inside its own tile, over no other window: it stays tiled and
    // goes back to its frame.
    fx.shared.held.lock().unwrap().clear();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window: WindowId::new(1),
            target: DropTarget::Position { x: 100, y: 100 },
        });
    let after = fx.tick();
    assert!(
        after.iter().any(|line| line == "geometry:1:0,0,500x800"),
        "{after:?}"
    );
}

/// The window is grabbed while its frame order is still being checked, so the order is given up.
#[test]
fn a_dropped_window_returns_at_once_after_its_order_was_given_up() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    let window = WindowId::new(1);
    let grabbed = rect(12, 25, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = grabbed;
    inventory.windows[0].client = grabbed;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(BackendEvent::WindowFrameChanged {
        window,
        frame: grabbed,
    });
    let given_up = (0..10).any(|_| {
        fx.tick();
        clock.advance(RetryPolicy::default().settle_timeout);
        divergence_of(&fx, 1).is_some_and(|divergence| divergence.exhausted)
    });
    assert!(given_up, "{:?}", divergence_of(&fx, 1));

    fx.shared.held.lock().unwrap().insert(window);
    fx.push_event(BackendEvent::WindowDragged {
        window,
        frame: grabbed,
    });
    let during = fx.tick();
    assert_eq!(count(&during, "geometry:1:"), 0, "{during:?}");

    fx.shared.held.lock().unwrap().clear();
    fx.push_event(BackendEvent::WindowDropped {
        window,
        target: DropTarget::Position { x: 100, y: 100 },
    });
    let after = fx.tick();
    assert!(
        after.iter().any(|line| line == "geometry:1:0,0,500x800"),
        "{after:?}"
    );
}

#[test]
fn user_drag_does_not_restore_a_superseded_target() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\nmouse-swaps-windows: true\n");
    let clock = fx.manual_clock();
    let tiled1 = fx
        .session
        .state()
        .window(WindowId::new(1))
        .unwrap()
        .observed
        .frame;
    let tiled2 = fx
        .session
        .state()
        .window(WindowId::new(2))
        .unwrap()
        .observed
        .frame;
    assert_eq!(tiled1, Some(rect(0, 0, 500, 800)));
    assert_eq!(tiled2, Some(rect(500, 0, 500, 800)));

    // User drags window 1 over window 2 (candidate swap target).
    let dragged_over_2 = rect(550, 100, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = dragged_over_2;
    inventory.windows[0].client = dragged_over_2;
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.shared.held.lock().unwrap().insert(WindowId::new(1));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDragged {
            window: WindowId::new(1),
            frame: dragged_over_2,
        });
    let mut during = fx.tick();
    for _ in 0..2 {
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        during.extend(fx.tick());
    }
    assert_eq!(count(&during, "geometry:1:"), 0, "{during:?}");
    assert_eq!(count(&during, "geometry:2:"), 0, "{during:?}");
    assert_eq!(divergence_of(&fx, 2), None);

    // User continues dragging far away outside the grid and drops there.
    let dragged_far = rect(2500, 1000, 500, 800);
    inventory.windows[0].frame = dragged_far;
    inventory.windows[0].client = dragged_far;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDragged {
            window: WindowId::new(1),
            frame: dragged_far,
        });
    fx.tick();

    fx.shared.held.lock().unwrap().clear();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window: WindowId::new(1),
            target: DropTarget::Position { x: 2500, y: 1000 },
        });
    let mut after = fx.tick();
    for _ in 0..2 {
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        after.extend(fx.tick());
    }
    let state1 = fx.session.state().window(WindowId::new(1)).unwrap();
    // The drop outside the grid floats window 1 at the drop, and the swap
    // candidate the drag passed over earlier is never completed behind it.
    assert!(state1.is_floating(), "dropped outside the grid: {state1:?}");
    // No swap: window 2 is never moved into window 1's old tile.
    assert_eq!(count(&after, "geometry:2:0,0,500x800"), 0, "{after:?}");
    // No restore: window 1 is never pulled back into its old tile.
    assert_eq!(count(&after, "geometry:1:0,0,500x800"), 0, "{after:?}");
    assert_eq!(count(&after, "geometry:1:"), 0, "{after:?}");
}

#[test]
fn a_drop_at_the_output_edge_is_outside_the_tiling_grid() {
    let mut fx = fixture(CONFIG);
    let mut inventory = snapshot();
    inventory.windows.truncate(1);
    // The point past the edge belongs to no other monitor.
    inventory.outputs.truncate(1);
    let dragged = rect(500, 100, 500, 800);
    inventory.windows[0].frame = dragged;
    inventory.windows[0].client = dragged;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared.held.lock().unwrap().insert(WindowId::new(1));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDragged {
            window: WindowId::new(1),
            frame: dragged,
        });
    fx.tick();

    fx.shared.held.lock().unwrap().clear();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window: WindowId::new(1),
            target: DropTarget::Position { x: 1000, y: 100 },
        });
    let after = fx.tick();

    assert!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .is_floating(),
        "drop on output's exclusive right edge must leave tiled state"
    );
    assert_eq!(count(&after, "geometry:1:"), 0, "{after:?}");
}

/// A pointer resize holds the window for its whole length, as the backend
/// reports it, not between two `WindowResizedByMouse` events (the contract
/// emits one per live step and one on release, alike). Under the drag the
/// window manager swallows a request for it, so a request then would only
/// spend the order's budget.
#[test]
fn a_long_pointer_resize_ends_with_the_window_back_on_its_tile() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\nmouse-resizes-windows: true\n");
    let clock = fx.manual_clock();
    *fx.shared.apply_frames.lock().unwrap() = true;
    let window = WindowId::new(1);

    // The user grabs window 1's corner: wider (a new main-pane ratio) and
    // shorter than its tile, which keeps the full height.
    let resized = rect(0, 0, 600, 700);
    let mut inventory = snapshot();
    inventory.windows[0].frame = resized;
    inventory.windows[0].client = resized;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared.held.lock().unwrap().insert(window);
    let resize = BackendEvent::WindowResizedByMouse {
        window,
        frame: resized,
    };
    fx.push_event(resize);
    let mut during = fx.tick();
    // The user keeps the button down, still, for 2.4 s.
    for _ in 0..12 {
        clock.advance(Duration::from_millis(200));
        during.extend(fx.tick());
        assert_eq!(divergence_of(&fx, 1), None, "{during:?}");
    }
    assert_eq!(count(&during, "swallowed:1"), 0, "{during:?}");
    assert_eq!(count(&during, "geometry:1:"), 0, "{during:?}");

    // Release: the backend lets the window go and reports the final frame.
    fx.shared.held.lock().unwrap().clear();
    fx.push_event(resize);
    let after = fx.tick();
    assert!(
        after.iter().any(|line| line == "geometry:1:0,0,600x800"),
        "{after:?}"
    );
    // The next inventory shows it back on its tile, and nothing diverges.
    clock.advance(RetryPolicy::default().settle_timeout);
    fx.tick();
    assert_eq!(
        fx.session.state().window(window).unwrap().observed.frame,
        Some(rect(0, 0, 600, 800))
    );
    assert_eq!(divergence_of(&fx, 1), None);
}

#[test]
fn a_minimized_tiled_window_is_never_corrected() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    // The user minimizes tiled window 1; the window manager keeps it off its
    // tile meanwhile.
    let mut inventory = snapshot();
    inventory.windows[0].state.iconic = tessera_core::observed::Observed::Known(true);
    inventory.windows[0].frame = off_plan_frame();
    inventory.windows[0].client = inventory.windows[0].frame;
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowStateChanged {
            window: WindowId::new(1),
            state: inventory.windows[0].state,
        });
    let mut sent = fx.tick();
    for _ in 0..4 {
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        sent.extend(fx.tick());
        assert_eq!(divergence_of(&fx, 1), None);
        assert!(
            !fx.session
                .last_reconciliation()
                .pending
                .contains(&WindowId::new(1))
        );
    }
    assert_eq!(count(&sent, "geometry:1:"), 0, "{sent:?}");
    // Its neighbour takes the room it left.
    assert!(
        sent.iter().any(|line| line == "geometry:2:0,0,1000x800"),
        "{sent:?}"
    );
}

#[test]
fn switching_workspace_drops_frame_orders_of_the_previous_workspace() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    // The user switches to workspace 1; the three windows stay on 0.
    let mut inventory = snapshot();
    inventory.workspace = BackendWorkspaceId::new(1);
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WorkspaceChanged(BackendWorkspaceId::new(1)));
    fx.tick();

    // The windows left behind are moved while the user is away.
    for window in &mut inventory.windows {
        window.frame = off_plan_frame();
        window.client = window.frame;
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    let mut sent = Vec::new();
    for _ in 0..4 {
        sent.extend(fx.tick());
        let reconciliation = fx.session.last_reconciliation();
        assert_eq!(reconciliation.corrections, vec![]);
        assert_eq!(reconciliation.divergences, vec![]);
        assert_eq!(reconciliation.pending, vec![]);
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }
    assert_eq!(count(&sent, "geometry:"), 0, "{sent:?}");
}

#[test]
fn restoring_initial_geometry_goes_through_the_conciliator() {
    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    // Tiling moved windows 1 and 2; window 3 is alone on output B and still
    // sits at the frame it had when it first appeared.
    let mut inventory = snapshot();
    inventory.windows[0].frame = rect(0, 0, 1000, 400);
    inventory.windows[1].frame = rect(0, 400, 1000, 400);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.tick();

    fx.session.handle(Input::Shutdown).result.unwrap();

    assert_eq!(
        fx.session.last_reconciliation().corrections,
        vec![
            Correction::RequestFrame {
                window: WindowId::new(1),
                frame: rect(0, 0, 500, 800),
            },
            Correction::RequestFrame {
                window: WindowId::new(2),
                frame: rect(500, 0, 500, 800),
            },
        ]
    );
    assert_eq!(
        fx.shared.take(),
        vec![
            "geometry:1:0,0,500x800".to_owned(),
            "geometry:2:500,0,500x800".to_owned(),
        ]
    );
}

/// A client that resizes itself back after every satisfied observation cannot
/// keep the conciliator requesting forever: the budget refills only after the
/// order was stable for `settle_timeout`, and this client never
/// stays satisfied that long. A regrowth after one repeated request does not
/// establish a floor without distinct settled requests.
#[test]
fn a_client_that_resizes_itself_back_is_requested_a_bounded_number_of_times() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    // Window 1's frame order, satisfied since the session loaded.
    let tile = rect(0, 0, 500, 800);
    // The size the client keeps going back to.
    let own = rect(0, 0, 520, 800);
    let mut inventory = snapshot();
    let mut requests = 0;
    let mut applied = tile;
    // Counts the frames Tessera asked for window 1 in `log` and remembers
    // the last one as the frame the window manager applied.
    let tick = |fx: &mut Fixture, applied: &mut Rect| {
        let log = fx.tick();
        let asked = count(&log, "geometry:1:");
        if asked > 0 {
            *applied = last_requested(&log, 1);
        }
        asked
    };
    for _ in 0..20 {
        // The client resizes itself back to its own size.
        inventory.windows[0].frame = own;
        inventory.windows[0].client = own;
        *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowFrameChanged {
                window: WindowId::new(1),
                frame: own,
            });
        requests += tick(&mut fx, &mut applied);
        clock.advance(Duration::from_millis(100));
        // The window manager applied Tessera's request: the next inventory
        // read shows the frame it asked for, and the order is satisfied.
        inventory.windows[0].frame = applied;
        inventory.windows[0].client = applied;
        *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
        requests += tick(&mut fx, &mut applied);
        clock.advance(Duration::from_millis(100));
    }
    assert!(
        requests <= 3,
        "the conciliator kept requesting: {requests} requests in 20 cycles"
    );
    assert_eq!(
        applied, tile,
        "repeated observations of one request cannot establish a floor"
    );
    assert!(
        fx.session
            .state()
            .minimum_floor(WindowId::new(1))
            .is_unknown()
    );
}

/// A window only the inventory brings, with no `WindowAppeared`, is planned by
/// the central reconciler and converges: one request, then silence.
#[test]
fn a_window_that_only_the_inventory_brings_converges_through_the_reconciler() {
    let mut first = snapshot();
    first.windows.truncate(1);
    let mut fx = fixture_with("layouts:\n  - tall\n", Some(first.clone()));
    let clock = fx.manual_clock();
    for id in [1, 4] {
        fx.shared.metadata.lock().unwrap().insert(
            WindowId::new(id),
            tessera_backend::facets::WindowMetadata {
                minimum_size: None,
                ..Default::default()
            },
        );
    }
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WorkspaceChanged(BackendWorkspaceId::new(0)));
    fx.tick();
    fx.shared.take();

    let mut brought = first;
    brought
        .windows
        .push(window(4, SCREEN_A, rect(20, 20, 600, 600)));
    *fx.shared.inventory.lock().unwrap() = Some(brought);
    clock.advance(Duration::from_secs(1));
    let log = fx.tick();
    assert!(fx.session.state().window(WindowId::new(4)).is_some());
    let output = *fx.session.state().work_areas().keys().next().unwrap();
    assert!(
        fx.session
            .state()
            .placements_for_output(output)
            .unwrap()
            .iter()
            .any(|placement| placement.window == WindowId::new(4))
    );
    requested_frame(&fx, 4);
    assert_eq!(count(&log, "geometry:4:"), 1, "{log:?}");

    clock.advance(Duration::from_secs(1));
    let log = fx.tick();
    assert!(divergence_of(&fx, 4).is_none());
    assert_eq!(count(&log, "geometry:"), 0, "{log:?}");

    clock.advance(Duration::from_secs(1));
    let log = fx.tick();
    assert_eq!(count(&log, "geometry:"), 0, "{log:?}");
}

/// A window that only leaves the inventory (no `WindowDisappeared`) frees its
/// tile: the central reconciler plans the window left.
#[test]
fn a_window_that_only_the_inventory_takes_away_is_replanned_through_the_reconciler() {
    let mut fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    let clock = fx.manual_clock();
    *fx.shared.apply_frames.lock().unwrap() = true;
    for _ in 0..3 {
        clock.advance(Duration::from_secs(1));
        fx.tick();
    }
    let mut left = snapshot();
    left.windows.truncate(1);
    *fx.shared.inventory.lock().unwrap() = Some(left);
    clock.advance(Duration::from_secs(1));
    let log = fx.tick();
    assert!(fx.session.state().window(WindowId::new(2)).is_none());
    let output = *fx.session.state().work_areas().keys().next().unwrap();
    let placed = fx
        .session
        .state()
        .placements_for_output(output)
        .unwrap()
        .iter()
        .find(|placement| placement.window == WindowId::new(1))
        .unwrap()
        .frame;
    assert_eq!(placed, fx.session.state().work_areas()[&output]);
    assert_eq!(requested_frame(&fx, 1), placed);
    assert_eq!(count(&log, "geometry:1:"), 1, "{log:?}");

    clock.advance(Duration::from_secs(1));
    fx.tick();
    clock.advance(Duration::from_secs(1));
    let log = fx.tick();
    assert_eq!(count(&log, "geometry:"), 0, "{log:?}");
}

/// A command that changes what the workspace tiles already retiles; the next
/// observation of the same inventory finds the plan covering it and owes no
/// second relayout.
#[test]
fn a_command_that_changes_the_tiled_set_owes_no_second_relayout() {
    let mut fx = fixture(CONFIG);
    fx.tick();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetWindowFloating {
            window: WindowId::new(2),
            floating: true,
        },
    ))
    .map(drop)
    .unwrap();
    let ((), log) = capture_logs("debug", || {
        fx.tick();
    });
    assert!(!log.contains("relayout="), "{log}");
}

#[test]
fn a_window_the_inventory_alone_brings_into_the_main_pane_lets_swap_main_restore_the_old_main() {
    let config = "layouts:\n  - tall\n  - wide\nnew-windows-to-main: true\n";
    let mut fx = fixture_with(config, Some(snapshot()));
    fx.tick();
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, rect(20, 20, 500, 800)));
    inventory.active_window = Some(WindowId::new(4));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.session.handle(Input::Tick).result.unwrap();
    let ids = [4, 1, 2].map(WindowId::new);
    let order = |fx: &Fixture| {
        let state = fx.session.state();
        state.area_members(state.workspace, state.ordered_outputs()[0])
    };
    assert_eq!(order(&fx), ids);
    fx.handle(tessera_app::wiring::Input::Command(Command::SwapMain))
        .map(drop)
        .unwrap();
    assert_eq!(order(&fx), [1, 4, 2].map(WindowId::new));
}

/// With tiling off no plan is committed, so a command that changes the tiled
/// set must still move the recorded set: the next observation finds nothing
/// to relayout and orders no frame.
#[test]
fn a_float_toggle_with_tiling_off_owes_no_relayout_on_the_next_tick() {
    let mut fx = fixture(CONFIG);
    fx.tick();
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleTiling))
        .map(drop)
        .unwrap();
    assert!(!fx.session.state().policy.tiling_enabled);
    fx.tick();
    fx.shared.take();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetWindowFloating {
            window: WindowId::new(2),
            floating: true,
        },
    ))
    .map(drop)
    .unwrap();
    let (log, trace) = capture_logs("debug", || fx.tick());
    assert!(!trace.contains("relayout="), "{trace}");
    assert_eq!(count(&log, "geometry:"), 0, "{log:?}");
}

// ---------------------------------------------------------------------------
// A frame request the backend answers `PendingConfirmation` is not a refusal:
// the reconciler waits `settle_timeout`, asks again up to `max_attempts`, and
// then gives up with the `WindowNotPlaced` warning.
// ---------------------------------------------------------------------------

/// The window of a [`PendingBackend`]: where it sits, and when a frame
/// request lands (measured from the first request), if ever.
struct PendingWindow {
    origin: Rect,
    lands_after: Option<Duration>,
    present: bool,
    requests: Vec<(std::time::Instant, Rect)>,
}

struct PendingFactory {
    window: std::sync::Arc<std::sync::Mutex<PendingWindow>>,
    clock: ManualClock,
}

impl tessera_backend::BackendFactory for PendingFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> tessera_backend::Probe {
        tessera_backend::Probe::available(INTERACTIVE_WINDOW_OPERATIONS)
    }

    fn open(
        &self,
        _probe: &tessera_backend::Probe,
    ) -> Result<Box<dyn tessera_backend::SessionDriver>, tessera_backend::BackendError> {
        let (shown, asked) = (self.window.clone(), self.window.clone());
        let (read_clock, ask_clock) = (self.clock.clone(), self.clock.clone());
        Ok(Box::new(
            StaticDriver::new(
                move || {
                    let window_state = shown.lock().unwrap();
                    let landed = window_state.lands_after.zip(window_state.requests.first());
                    let frame = match landed {
                        Some((lag, (sent, target))) if read_clock.now() >= *sent + lag => *target,
                        _ => window_state.origin,
                    };
                    let mut inventory = snapshot();
                    inventory.windows = if window_state.present {
                        vec![window(1, SCREEN_A, frame)]
                    } else {
                        Vec::new()
                    };
                    inventory.active_window = window_state.present.then(|| WindowId::new(1));
                    inventory
                },
                OneWorkspace::new([WindowId::new(1)], Some(WindowId::new(1))),
            )
            .geometry(move |_, target| {
                let now = ask_clock.now();
                asked.lock().unwrap().requests.push((now, target));
                Ok(tessera_backend::OperationResult::PendingConfirmation {
                    operation_id: tessera_backend::OperationId::FIRST,
                    deadline: now + DEFAULT_CONFIRMATION_TIMEOUT,
                })
            }),
        ))
    }
}

struct PendingRun {
    session: tessera_app::wiring::App,
    clock: ManualClock,
    window: std::sync::Arc<std::sync::Mutex<PendingWindow>>,
    warnings: usize,
    _dir: tempfile::TempDir,
}

impl PendingRun {
    /// A session over a backend that answers every frame request
    /// `PendingConfirmation`; the request lands `lands_after` later, or never.
    /// Window 1 appears off its tile on the first [`Self::tick`].
    fn new(lands_after: Option<Duration>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("tessera.yml");
        std::fs::write(&config, CONFIG).unwrap();
        let clock = ManualClock::new();
        let window = std::sync::Arc::new(std::sync::Mutex::new(PendingWindow {
            origin: off_plan_frame(),
            lands_after,
            present: false,
            requests: Vec::new(),
        }));
        let factory: &'static PendingFactory = Box::leak(Box::new(PendingFactory {
            window: window.clone(),
            clock: clock.clone(),
        }));
        let registry = tessera_backend::BackendRegistry::new().register(factory);
        let (mut session, _) =
            tessera_app::wiring::App::load_with_registry(config, "en", &registry).unwrap();
        session.set_clock(Box::new(clock.clone()));
        Self {
            session,
            clock,
            window,
            warnings: 0,
            _dir: dir,
        }
    }

    fn tick(&mut self) {
        let handled = self.session.handle(Input::Tick);
        handled.result.unwrap();
        let not_placed = tessera_ui::hud::hud_text(
            tessera_ui::hud::HudMessage::WindowNotPlaced { app: "" },
            &tessera_i18n::Localizer::with_locale("en"),
        );
        self.warnings += handled
            .feedback
            .iter()
            .filter(|notice| notice.text.starts_with(&not_placed))
            .count();
    }

    /// Window 1 appears; the first tick requests its frame. Returns when.
    fn appear(&mut self) -> std::time::Instant {
        self.window.lock().unwrap().present = true;
        self.tick();
        let window = self.window.lock().unwrap();
        assert_eq!(window.requests.len(), 1, "{:?}", window.requests);
        window.requests[0].0
    }

    fn requests(&self) -> usize {
        self.window.lock().unwrap().requests.len()
    }

    /// Ticks every 100 ms for `total` of manual time.
    fn run_for(&mut self, total: Duration) {
        for _ in 0..(total.as_millis() / 100) {
            self.clock.advance(Duration::from_millis(100));
            self.tick();
        }
    }
}

#[test]
fn a_pending_frame_that_lands_before_the_backend_deadline_is_not_sent_again() {
    // 700 ms is later than the settle timeout of the core, but the backend asked for longer.
    for lands_after in [200, 700] {
        let mut run = PendingRun::new(Some(Duration::from_millis(lands_after)));
        run.appear();
        run.run_for(DEFAULT_CONFIRMATION_TIMEOUT * 3);
        assert_eq!(run.requests(), 1, "lands after {lands_after} ms");
        assert_eq!(run.session.divergences(), Vec::new());
        assert_eq!(run.warnings, 0);
    }
}

#[test]
fn a_pending_frame_that_lands_late_is_sent_again_once_at_the_deadline() {
    let mut run = PendingRun::new(Some(
        DEFAULT_CONFIRMATION_TIMEOUT + Duration::from_millis(200),
    ));
    let sent = run.appear();
    assert_eq!(
        run.session.next_deadline(),
        Some(sent + DEFAULT_CONFIRMATION_TIMEOUT)
    );

    run.run_for(DEFAULT_CONFIRMATION_TIMEOUT - Duration::from_millis(100));
    assert_eq!(run.requests(), 1, "nothing is resent before the deadline");
    run.run_for(Duration::from_millis(100));
    assert_eq!(run.requests(), 2);
    assert_eq!(
        run.window.lock().unwrap().requests[1].0,
        sent + DEFAULT_CONFIRMATION_TIMEOUT
    );

    run.run_for(DEFAULT_CONFIRMATION_TIMEOUT * 3);
    assert_eq!(run.requests(), 2, "the window landed: no third request");
    assert_eq!(run.session.divergences(), Vec::new());
    assert_eq!(run.warnings, 0);
}

#[test]
fn a_pending_frame_that_never_lands_is_retried_then_given_up_with_one_warning() {
    let mut run = PendingRun::new(None);
    run.appear();
    let policy = RetryPolicy::default();
    // Past the last deadline, and before an order given up on is armed again.
    run.run_for(
        DEFAULT_CONFIRMATION_TIMEOUT * u32::from(policy.max_attempts) + policy.settle_timeout * 3,
    );
    assert_eq!(run.requests(), usize::from(policy.max_attempts));
    assert_eq!(run.warnings, 1);
    assert!(
        run.session
            .divergences()
            .iter()
            .any(|divergence| divergence.exhausted)
    );
}

/// The HUD move rides the event-driven submit when the backend offers one:
/// the synchronous request (xfwm4 blocks the loop inside it) is the fallback.
#[test]
fn the_hud_move_goes_through_submit_not_the_synchronous_request() {
    let fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    let hud = tessera_ui::hud::NativeWindow {
        id: 900,
        width: 400,
        height: 100,
    };
    // The fake answers `submit` only for a held window.
    fx.shared.held.lock().unwrap().insert(WindowId::new(900));
    fx.shared.take();

    assert!(fx.session.place_hud(hud));

    let log = fx.shared.take();
    assert!(
        log.iter().any(|line| line == "swallowed:900"),
        "submit not used: {log:?}"
    );
    assert!(
        !log.iter().any(|line| line.starts_with("geometry:900:")),
        "request reached: {log:?}"
    );
}
