// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_frame_the_backend_ignores_is_requested_again_then_reported() {
    let mut fx = fixture(CONFIG);
    fx.every_window_goes_back();
    let clock = fx.manual_clock();
    let stuck = rect(20, 20, 600, 600);
    window_four_appears(&mut fx, stuck);

    let first = fx.tick();
    assert_eq!(count(&first, "geometry:4:"), 1, "{first:?}");
    let planned = requested_frame(&fx, 4);
    // The window took the frame and went back to where it was: the request is
    // sent again at once.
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

/// A client that resizes itself back after every satisfied observation cannot
/// keep the conciliator requesting forever: the budget refills only after the
/// order was stable for `settle_timeout`, and this client never
/// stays satisfied that long. A regrowth after one repeated request does not
/// establish a floor without distinct settled requests.
#[test]
fn a_client_that_resizes_itself_back_is_requested_a_bounded_number_of_times() {
    let mut fx = fixture(CONFIG);
    fx.every_window_goes_back();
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
