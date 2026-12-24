// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_window_limit_minimize_that_does_not_take_effect_is_retried_then_reported() {
    use std::time::Duration;
    use tessera_core::conciliation::{Divergence, DivergenceKind};
    let mut fx = five_windows_over_a_limit_of_three();
    let clock = fx.manual_clock();
    // The startup layout applied the limit: windows 2 and 3 were ordered
    // iconified and the first request went out. The fake window manager
    // never iconifies anything.
    let mut sent = fx.tick();
    let pending = &fx.session.last_reconciliation().pending;
    assert!(
        pending.contains(&WindowId::new(2)) && pending.contains(&WindowId::new(3)),
        "{:?}",
        fx.session.last_reconciliation()
    );
    assert_eq!(count(&sent, "minimize:"), 0, "{sent:?}");

    clock.advance(Duration::from_millis(500));
    sent.extend(fx.tick());
    assert_eq!(count(&sent, "minimize:2"), 1, "{sent:?}");
    assert_eq!(count(&sent, "minimize:3"), 1, "{sent:?}");

    clock.advance(Duration::from_millis(500));
    for tick in 0..3 {
        sent.extend(fx.tick());
        // A command re-tiles and re-applies the limit: the order given up
        // stays given up.
        sent.extend(retile_by_command(&mut fx));
        assert_eq!(count(&sent, "minimize:"), 2, "tick {tick}: {sent:?}");
        for window in [2, 3] {
            assert!(
                fx.session
                    .last_reconciliation()
                    .divergences
                    .contains(&Divergence {
                        window: WindowId::new(window),
                        kind: DivergenceKind::StillMapped,
                        attempts: 2,
                        exhausted: true,
                    }),
                "tick {tick}: {:?}",
                fx.session.last_reconciliation()
            );
        }
        clock.advance(Duration::from_millis(1000));
    }
}

#[test]
fn a_window_the_user_restores_is_not_minimized_again_by_the_window_limit() {
    // The startup layout ordered windows 2 and 3 iconified.
    let mut fx = five_windows_over_a_limit_of_three();

    // The window manager iconifies them.
    let mut inventory = fx.shared.inventory.lock().unwrap().clone().unwrap();
    for info in &mut inventory.windows[1..3] {
        info.state.iconic = tessera_core::observed::Observed::Known(true);
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    for window in [2, 3] {
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowStateChanged {
                window: WindowId::new(window),
                state: inventory.windows[window as usize - 1].state,
            });
    }
    fx.tick();

    // The user restores window 2 from the taskbar. It is still over the
    // limit, but Tessera does not fight the user's choice.
    inventory.windows[1].state.iconic = tessera_core::observed::Observed::Known(false);
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowStateChanged {
            window: WindowId::new(2),
            state: inventory.windows[1].state,
        });
    let mut after = fx.tick();
    after.extend(retile_by_command(&mut fx));
    after.extend(fx.tick());
    assert_eq!(count(&after, "minimize:"), 0, "{after:?}");
    assert_eq!(
        fx.session
            .state()
            .effective_minimized(fx.session.state().window(WindowId::new(2)).unwrap()),
        tessera_core::observed::Observed::Known(false)
    );
}

#[test]
fn a_given_up_window_limit_iconify_is_forgotten_once_the_window_is_tiled_again() {
    use std::time::Duration;
    use tessera_core::conciliation::DivergenceKind;
    use tessera_ui::preferences::PreferencesChange;
    let mut fx = five_windows_over_a_limit_of_three();
    let clock = fx.manual_clock();
    // The fake window manager never iconifies windows 2 and 3: the
    // conciliator retries, gives up, and the next observation counts them as
    // open windows again.
    for _ in 0..3 {
        clock.advance(Duration::from_millis(500));
        fx.tick();
    }
    let still_mapped = |fx: &Fixture| {
        fx.session
            .divergences()
            .iter()
            .filter(|divergence| divergence.kind == DivergenceKind::StillMapped)
            .map(|divergence| divergence.window.raw())
            .collect::<Vec<_>>()
    };
    assert_eq!(still_mapped(&fx), vec![2, 3]);

    // The limit is lifted: a layout places windows 2 and 3 again, and the
    // iconify nobody wants any more stops being reported.
    apply_change(&mut fx.session, PreferencesChange::SetWindowMaxCount(0)).unwrap();
    fx.tick();
    for window in [2, 3] {
        assert!(
            fx.session
                .state()
                .placements_for_output(
                    fx.session
                        .state()
                        .window(WindowId::new(window))
                        .unwrap()
                        .output()
                )
                .unwrap()
                .iter()
                .any(|placement| placement.window == WindowId::new(window)),
            "window {window} is tiled again"
        );
    }
    assert_eq!(still_mapped(&fx), Vec::<u64>::new());
}

#[test]
fn lowering_the_window_limit_in_preferences_minimizes_the_windows_over_it() {
    use std::time::Duration;
    use tessera_ui::preferences::PreferencesChange;
    let mut inventory = snapshot();
    inventory.windows = (1..=5)
        .map(|id| window(id, SCREEN_A, rect(0, 0, 500, 800)))
        .collect();
    let mut fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    let clock = fx.manual_clock();

    apply_change(&mut fx.session, PreferencesChange::SetWindowMaxCount(3)).unwrap();
    let mut sent = fx.shared.take();
    // Windows 2 and 3 are over the limit, as the command path selects them.
    assert_eq!(count(&sent, "minimize:2"), 1, "{sent:?}");
    assert_eq!(count(&sent, "minimize:3"), 1, "{sent:?}");
    assert_eq!(count(&sent, "minimize:"), 2, "{sent:?}");

    // Through the conciliator: the fake window manager never iconifies
    // them, so the order is retried once.
    clock.advance(Duration::from_millis(500));
    sent.extend(fx.tick());
    assert_eq!(count(&sent, "minimize:2"), 2, "{sent:?}");
}

fn minimized(fx: &Fixture, window: u64) -> bool {
    let state = fx.session.state();
    state
        .effective_minimized(state.window(WindowId::new(window)).unwrap())
        .is_known_true()
}

/// Ticks `times`, letting the retry budget's settle time pass between ticks.
fn run(fx: &mut Fixture, times: usize) -> Vec<Result<Reply, tessera_app::AppError>> {
    use std::time::Duration;
    let clock = fx.manual_clock();
    (0..times)
        .map(|_| {
            clock.advance(Duration::from_millis(500));
            fx.session.handle(Input::Tick).result
        })
        .collect()
}

#[test]
fn the_window_limit_asks_the_backend_to_iconify() {
    let mut fx = five_windows_over_a_limit_of_three();
    run(&mut fx, 1);
    let mut sent = fx.shared.take();
    for outcome in run(&mut fx, 2) {
        outcome.unwrap();
    }
    sent.extend(fx.shared.take());
    assert_eq!(count(&sent, "minimize:2"), 1, "{sent:?}");
    assert_eq!(count(&sent, "minimize:3"), 1, "{sent:?}");
}

#[test]
fn a_backend_without_iconify_support_reports_an_error_for_the_window_limit() {
    let mut fx = five_windows_over_a_limit_of_three();
    *fx.shared.faults.unsupported_minimize.lock().unwrap() = true;
    let outcomes = run(&mut fx, 4);
    assert!(
        outcomes.iter().any(|r| r
            .as_ref()
            .is_err_and(|e| e.message_id() == tessera_app::message_ids::BACKEND_UNSUPPORTED)),
        "{outcomes:?}"
    );
    assert!(!minimized(&fx, 2) && !minimized(&fx, 3));
}

#[test]
fn a_window_limit_iconify_that_cannot_be_sent_is_given_up() {
    use tessera_core::conciliation::DivergenceKind;
    let mut fx = five_windows_over_a_limit_of_three();
    *fx.shared.faults.fail_minimize.lock().unwrap() = true;
    let outcomes = run(&mut fx, 4);
    assert!(
        outcomes.iter().any(Result::is_err),
        "the failed send is reported: {outcomes:?}"
    );
    assert!(
        !minimized(&fx, 2) && !minimized(&fx, 3),
        "nothing is iconified"
    );
    // The fake manager never iconifies, so the retry budget is spent and the give-up reported.
    assert!(
        fx.session
            .divergences()
            .iter()
            .any(|d| d.kind == DivergenceKind::StillMapped && d.exhausted),
        "{:?}",
        fx.session.divergences()
    );
}

#[test]
fn a_denied_window_limit_iconify_is_given_up_and_reported() {
    use tessera_core::conciliation::DivergenceKind;
    let mut fx = five_windows_over_a_limit_of_three();
    *fx.shared.faults.deny_minimize.lock().unwrap() = true;
    for outcome in run(&mut fx, 4) {
        outcome.unwrap();
    }
    assert!(!minimized(&fx, 2) && !minimized(&fx, 3));
    assert!(
        fx.session
            .divergences()
            .iter()
            .any(|d| d.kind == DivergenceKind::StillMapped && d.exhausted),
        "{:?}",
        fx.session.divergences()
    );
}

/// Reports window `id` minimized, or not, as the window manager does.
fn report_iconic(fx: &Fixture, id: u64, on: bool) {
    let mut inventory = fx.shared.inventory.lock().unwrap().clone().unwrap();
    let info = inventory
        .windows
        .iter_mut()
        .find(|info| info.window == WindowId::new(id))
        .unwrap();
    info.state.iconic = tessera_core::observed::Observed::Known(on);
    let state = info.state;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowStateChanged {
            window: WindowId::new(id),
            state,
        });
}

#[test]
fn a_window_the_user_minimizes_stays_minimized_and_no_order_names_it() {
    let mut fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    fx.tick();
    report_iconic(&fx, 1, true);
    let mut sent = fx.tick();
    sent.extend(retile_by_command(&mut fx));
    sent.extend(fx.tick());

    assert!(
        sent.iter().all(|entry| !entry.ends_with(":1")),
        "Tessera sends nothing for the window the user minimized: {sent:?}"
    );
    assert!(minimized(&fx, 1));
}

#[test]
fn a_window_limit_order_leaves_with_its_window_and_a_new_window_with_its_id_is_ordered_anew() {
    use tessera_ui::preferences::PreferencesChange;
    let mut fx = five_windows_over_a_limit_of_three();
    for outcome in run(&mut fx, 2) {
        outcome.unwrap();
    }
    let mut sent = fx.shared.take();
    assert_eq!(count(&sent, "minimize:2"), 1, "{sent:?}");
    report_iconic(&fx, 2, true);
    report_iconic(&fx, 3, true);
    sent.extend(fx.tick());

    // Window 2 closes; a new window takes its id and its place.
    let mut inventory = fx.shared.inventory.lock().unwrap().clone().unwrap();
    let mut reborn = inventory.windows[1].clone();
    inventory
        .windows
        .retain(|info| info.window != WindowId::new(2));
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(WindowId::new(2)));
    sent.extend(fx.tick());
    reborn.state.iconic = tessera_core::observed::Observed::Known(false);
    inventory.windows.insert(1, reborn);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(2)));
    for outcome in run(&mut fx, 3) {
        outcome.unwrap();
    }
    sent.extend(fx.shared.take());
    assert_eq!(count(&sent, "minimize:2"), 1, "{sent:?}");

    // The limit drops to one window: the new window 2 is over it, and the
    // order the closed window had does not stand in for its own.
    apply_change(&mut fx.session, PreferencesChange::SetWindowMaxCount(1)).unwrap();
    for outcome in run(&mut fx, 3) {
        outcome.unwrap();
    }
    sent.extend(fx.shared.take());

    assert_eq!(
        count(&sent, "minimize:2"),
        2,
        "the new window gets its own order: {sent:?}"
    );
}

#[test]
fn pausing_withdraws_a_held_window_limit_minimize() {
    use tessera_app::wiring::Input;
    use tessera_core::Command;
    let mut inventory = snapshot();
    inventory.windows = (1..=5)
        .map(|id| window(id, SCREEN_A, rect(0, 0, 500, 800)))
        .collect();
    let mut fx = fixture_with(
        "tiling-enabled: false\nlayouts: [tall]\nwindow-max-count: 3\n",
        Some(inventory),
    );
    fx.shared.held.lock().unwrap().insert(WindowId::new(2));
    fx.handle(Input::Command(Command::ToggleTiling)).unwrap();
    let sent = fx.shared.take();
    assert_eq!(count(&sent, "minimize:3"), 1);
    assert_eq!(count(&sent, "minimize:2"), 0);
    fx.handle(Input::Command(Command::ToggleTiling)).unwrap();
    fx.shared.held.lock().unwrap().clear();
    assert_eq!(count(&fx.tick(), "minimize:2"), 0);
    assert!(!fx.session.state().policy.tiling_enabled);
}
