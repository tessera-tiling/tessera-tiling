// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless integration coverage for mouse preference event handling and persistence.

use std::collections::BTreeMap;

use tessera_app::message_ids;
use tessera_app::wiring::{Input, preferences_model};
use tessera_backend::{BackendEvent, DropTarget, Snapshot, WindowId};
use tessera_core::WorkspaceId;

#[allow(unused_imports)]
use crate::ui_and_parity::common;
use common::mouse::{inventory_of, placed_frames as placed};
use common::{Fixture, LogCapture, SCREEN_A as OUTPUT, focused, rect, warped, window};

/// Two windows side by side on the work area, as `column` places them, on one workspace.
fn inventory() -> Snapshot {
    inventory_of(&[rect(0, 0, 1000, 800), rect(1000, 0, 1000, 800)], 1)
}

/// A session over a temporary configuration file, with the shared fake
/// backend reporting the two-window inventory.
///
/// The fixture is built here instead of through `common::fixture_with`
/// because this suite reads the geometry the startup pass requested: the
/// shared helper drains the log right after the session loads.
fn fixture(yaml: &str) -> Fixture {
    fixture_over(yaml, inventory())
}

/// [`fixture`] over a chosen inventory.
fn fixture_over(yaml: &str, observed: Snapshot) -> Fixture {
    common::fixture_with(yaml, Some(observed))
}

/// Everything the fake backend observed, in order.
fn log(fx: &Fixture) -> Vec<String> {
    fx.shared.log.lock().unwrap().clone()
}

/// Makes the inventory report window 1 where a drag toward window 2 left it,
/// before the drop: the conciliator corrects what it observes.
fn dragged_in_inventory(fx: &Fixture) {
    let mut observed = inventory();
    observed.windows[0].frame = rect(500, 0, 1000, 800);
    observed.windows[0].client = observed.windows[0].frame;
    *fx.shared.inventory.lock().unwrap() = Some(observed);
}

/// Drops the geometry recorded so far, keeping the other observations.
fn clear_geometry(fx: &Fixture) {
    fx.shared
        .log
        .lock()
        .unwrap()
        .retain(|entry| !entry.starts_with("geometry:"));
}

#[test]
fn focus_follows_mouse_preference_controls_pointer_enter_event() {
    for (enabled, expected) in [(true, vec![2]), (false, vec![])] {
        let mut fx = fixture(&format!(
            "layouts: [column]\nfocus-follows-mouse: {enabled}\n"
        ));
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::PointerEntered(WindowId::new(2)));
        fx.session.handle(Input::Tick).result.unwrap();
        assert_eq!(focused(&log(&fx)), expected);
    }
}

#[test]
fn mouse_resizes_preference_controls_resize_event() {
    let mut fx = fixture("layouts: [column]\nmouse-resizes-windows: true\n");
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowResizedByMouse {
            window: WindowId::new(2),
            frame: rect(700, 0, 1300, 800),
        });
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        placed(&log(&fx))
            .iter()
            .any(|(id, target)| *id == 2 && target.width() == 1300)
    );

    let mut disabled = fixture("layouts: [column]\nmouse-resizes-windows: false\n");
    disabled
        .shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowResizedByMouse {
            window: WindowId::new(2),
            frame: rect(700, 0, 1300, 800),
        });
    disabled.session.handle(Input::Tick).result.unwrap();
    assert!(
        !placed(&log(&disabled))
            .iter()
            .any(|(_, target)| target.width() == 1300)
    );
}

#[test]
fn mouse_swaps_preference_controls_drag_event() {
    for (enabled, expected_swap) in [(true, true), (false, false)] {
        let mut fx = fixture(&format!(
            "layouts: [column]\nmouse-swaps-windows: {enabled}\n"
        ));
        clear_geometry(&fx);
        dragged_in_inventory(&fx);
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowDropped {
                window: WindowId::new(1),
                target: DropTarget::Position { x: 1500, y: 400 },
            });
        fx.session.handle(Input::Tick).result.unwrap();
        let effects = placed(&log(&fx));
        let latest: BTreeMap<_, _> = effects.into_iter().collect();
        if expected_swap {
            assert_eq!(latest.get(&1), Some(&rect(1000, 0, 1000, 800)));
            assert_eq!(latest.get(&2), Some(&rect(0, 0, 1000, 800)));
        } else {
            assert_eq!(latest.get(&1), Some(&rect(0, 0, 1000, 800)));
            assert_eq!(
                latest.get(&2),
                None,
                "window 2 already sits in its slot, so it needs no request"
            );
        }
    }
}

#[test]
fn dropping_outside_the_grid_floats_the_window_and_keeps_it_floating() {
    // Floating is the drop behavior itself, not a swap: it must not depend on
    // the swap preference.
    for swaps in [true, false] {
        let mut fx = fixture(&format!(
            "layouts: [column]\nmouse-swaps-windows: {swaps}\n"
        ));
        clear_geometry(&fx);
        // Window 1 is dropped outside the grid: no output area covers the
        // pointer, so the window stays where the user put it.
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowDropped {
                window: WindowId::new(1),
                target: DropTarget::Position { x: 2500, y: 400 },
            });
        fx.session.handle(Input::Tick).result.unwrap();

        let window = fx.session.state().window(WindowId::new(1)).unwrap();
        assert!(
            window.is_floating(),
            "swaps={swaps}: dropped window must float"
        );
        assert!(
            !placed(&log(&fx)).iter().any(|(id, _)| *id == 1),
            "swaps={swaps}: the dropped window must not be re-tiled"
        );

        // The next tick, triggered by an unrelated event, keeps it floating.
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WorkspaceChanged(WorkspaceId::new(0)));
        fx.session.handle(Input::Tick).result.unwrap();
        assert!(
            fx.session
                .state()
                .window(WindowId::new(1))
                .unwrap()
                .is_floating()
        );
        assert!(
            !placed(&log(&fx)).iter().any(|(id, _)| *id == 1),
            "swaps={swaps}: the floating window must stay out of later re-tiles"
        );
    }
}

#[test]
fn a_drop_without_pointer_position_is_explicit() {
    // A backend that cannot read the global pointer (Wayland) either names
    // the window under the drop or says it does not know. The session never
    // invents a position from either answer.
    let dropped = |swaps: bool, target: DropTarget| {
        let mut fx = fixture(&format!(
            "layouts: [column]\nmouse-swaps-windows: {swaps}\n"
        ));
        clear_geometry(&fx);
        // The user dragged window 1 off its slot before releasing it, so the
        // inventory shows it displaced. The conciliator sends a
        // frame only to a window not already observed at it, so without the
        // displacement there would be nothing to put back.
        let mut displaced = inventory();
        displaced.windows[0].frame = rect(300, 200, 1000, 800);
        displaced.windows[0].client = rect(300, 200, 1000, 800);
        *fx.shared.inventory.lock().unwrap() = Some(displaced);
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowDropped {
                window: WindowId::new(1),
                target,
            });
        fx.session.handle(Input::Tick).result.unwrap();
        let floating = fx
            .session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .is_floating();
        let latest: BTreeMap<_, _> = placed(&log(&fx)).into_iter().collect();
        (floating, latest)
    };

    // Over a window: the swap a positioned drop over that window makes, and
    // only when swapping is on.
    let (floating, latest) = dropped(true, DropTarget::OverWindow(WindowId::new(2)));
    assert!(!floating, "a drop over a window never floats it");
    assert_eq!(latest.get(&1), Some(&rect(1000, 0, 1000, 800)));
    assert_eq!(latest.get(&2), Some(&rect(0, 0, 1000, 800)));
    let (floating, latest) = dropped(false, DropTarget::OverWindow(WindowId::new(2)));
    assert!(!floating);
    assert_eq!(latest.get(&1), Some(&rect(0, 0, 1000, 800)));
    assert_eq!(latest.get(&2), None);

    // Unknown: not a swap and not "outside the grid", so the window is not
    // floated and returns to its slot, whatever the swap preference says.
    for swaps in [true, false] {
        let (floating, latest) = dropped(swaps, DropTarget::Unknown);
        assert!(!floating, "swaps={swaps}: an unknown drop must not float");
        assert_eq!(
            latest.get(&1),
            Some(&rect(0, 0, 1000, 800)),
            "swaps={swaps}: the window returns to its slot"
        );
        assert_eq!(latest.get(&2), None, "swaps={swaps}: nothing was swapped");
    }
}

#[test]
fn an_over_window_drop_with_no_eligible_target_keeps_the_dragged_window_in_its_slot() {
    // The X11 adapter never emits `OverWindow`, so these answers only come
    // from a backend that resolves the window under the drop itself. Each
    // names a window the session may not swap with: the dragged window
    // itself, one it never saw, a minimized one, a floating one. None is
    // evidence the window left the grid, so none floats it, and the swap
    // preference changes nothing.
    #[derive(Clone, Copy, Debug)]
    enum Named {
        Itself,
        Unknown,
        Minimized,
        Floating,
    }
    for named in [
        Named::Itself,
        Named::Unknown,
        Named::Minimized,
        Named::Floating,
    ] {
        for swaps in [true, false] {
            let mut observed = inventory();
            observed
                .windows
                .push(window(3, OUTPUT, rect(500, 200, 400, 300)));
            if matches!(named, Named::Minimized) {
                observed.windows[2].state.iconic = tessera_core::observed::Observed::Known(true);
            }
            let mut fx = fixture_over(
                &format!("layouts: [column]\nmouse-swaps-windows: {swaps}\n"),
                observed,
            );
            if matches!(named, Named::Floating) {
                // Window 3 leaves the grid first, so it is floating.
                fx.shared
                    .events
                    .lock()
                    .unwrap()
                    .push(BackendEvent::WindowDropped {
                        window: WindowId::new(3),
                        target: DropTarget::Position { x: 2500, y: 400 },
                    });
                fx.session.handle(Input::Tick).result.unwrap();
                assert!(
                    fx.session
                        .state()
                        .window(WindowId::new(3))
                        .unwrap()
                        .is_floating(),
                    "{named:?}, swaps={swaps}: the setup floats window 3"
                );
            }
            let over = match named {
                Named::Itself => WindowId::new(1),
                Named::Unknown => WindowId::new(99),
                Named::Minimized | Named::Floating => WindowId::new(3),
            };
            clear_geometry(&fx);
            // The user dragged window 1 off its slot before releasing it, so
            // there is something to put back.
            let mut displaced = fx.shared.inventory.lock().unwrap().clone().unwrap();
            displaced.windows[0].frame = rect(300, 200, 1000, 800);
            displaced.windows[0].client = rect(300, 200, 1000, 800);
            *fx.shared.inventory.lock().unwrap() = Some(displaced);
            fx.shared
                .events
                .lock()
                .unwrap()
                .push(BackendEvent::WindowDropped {
                    window: WindowId::new(1),
                    target: DropTarget::OverWindow(over),
                });
            fx.session.handle(Input::Tick).result.unwrap();

            let label = format!("{named:?}, swaps={swaps}");
            assert!(
                !fx.session
                    .state()
                    .window(WindowId::new(1))
                    .unwrap()
                    .is_floating(),
                "{label}: the dragged window must not float"
            );
            let latest: BTreeMap<_, _> = placed(&log(&fx)).into_iter().collect();
            assert_eq!(
                latest.get(&1),
                Some(&rect(0, 0, 1000, 800)),
                "{label}: the dragged window returns to its slot"
            );
            assert_eq!(latest.get(&2), None, "{label}: nothing was swapped");
        }
    }
}

/// A swap preference switched on through the session is what the next launch
/// acts on: the reloaded session swaps on a drop.
#[test]
fn mouse_swaps_preference_changed_in_the_session_applies_after_reload() {
    let mut fx = fixture("layouts: [column]\nmouse-swaps-windows: false\n");
    common::apply_change(
        &mut fx.session,
        tessera_ui::PreferencesChange::SetMouseSwapsWindows(true),
    )
    .expect("the preference applies");

    let mut reloaded = common::reopen(&fx.config, &fx.shared);
    clear_geometry(&fx);
    dragged_in_inventory(&fx);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window: WindowId::new(1),
            target: DropTarget::Position { x: 1500, y: 400 },
        });
    reloaded.handle(Input::Tick).result.unwrap();
    let latest: BTreeMap<_, _> = placed(&log(&fx)).into_iter().collect();
    assert_eq!(latest.get(&1), Some(&rect(1000, 0, 1000, 800)));
    assert_eq!(latest.get(&2), Some(&rect(0, 0, 1000, 800)));
}

#[test]
fn present_mouse_defaults_apply_swap_and_resize() {
    // Neither preference is present, so the shared true defaults apply.
    let mut fx = fixture("layouts: [column]\n");
    dragged_in_inventory(&fx);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window: WindowId::new(1),
            target: DropTarget::Position { x: 1500, y: 400 },
        });
    fx.session.handle(Input::Tick).result.unwrap();
    let effects: BTreeMap<_, _> = placed(&log(&fx)).into_iter().collect();
    assert_eq!(effects.get(&1), Some(&rect(1000, 0, 1000, 800)));
    assert_eq!(effects.get(&2), Some(&rect(0, 0, 1000, 800)));
    let mut resize_fx = fixture("layouts: [column]\n");
    resize_fx
        .shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowResizedByMouse {
            window: WindowId::new(2),
            frame: rect(700, 0, 1300, 800),
        });
    resize_fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        placed(&log(&resize_fx))
            .iter()
            .any(|(id, target)| *id == 2 && target.width() == 1300)
    );
}

#[test]
fn preferences_window_model_mirrors_the_configuration_defaults() {
    // The preferences window renders the effective configuration, so the mouse
    // pane shows the same defaults the runtime applies.
    let fx = fixture("layouts: [column]\n");
    let model = preferences_model(&fx.session);
    assert!(!model.mouse.mouse_follows_focus);
    assert!(!model.mouse.focus_follows_mouse);
    assert!(model.mouse.mouse_swaps_windows);
    assert!(model.mouse.mouse_resizes_windows);

    let configured =
        fixture("layouts: [column]\nmouse-follows-focus: true\nmouse-swaps-windows: true\n");
    let model = preferences_model(&configured.session);
    assert!(model.mouse.mouse_follows_focus);
    assert!(model.mouse.mouse_swaps_windows);
}

#[test]
fn mouse_follows_focus_preference_triggers_warp_pointer() {
    let mut fx = fixture("layouts: [column]\nmouse-follows-focus: true\n");
    fx.handle(tessera_app::wiring::Input::Command(
        tessera_core::commands::Command::SetActiveWindow(Some(WindowId::new(2))),
    ))
    .map(drop)
    .unwrap();
    assert_eq!(warped(&log(&fx)), vec![2]);

    // When disabled, focus changes do not warp the pointer.
    let mut disabled = fixture("layouts: [column]\nmouse-follows-focus: false\n");
    disabled
        .session
        .handle(tessera_app::wiring::Input::Command(
            tessera_core::commands::Command::SetActiveWindow(Some(WindowId::new(2))),
        ))
        .result
        .map(drop)
        .unwrap();
    assert!(warped(&log(&disabled)).is_empty());
}

#[test]
fn a_mouse_swap_that_fails_is_reported_not_dropped() {
    let mut fx = fixture("layouts: [column]\nmouse-swaps-windows: true\n");
    clear_geometry(&fx);
    dragged_in_inventory(&fx);
    *fx.shared.faults.fail_geometry_connection.lock().unwrap() = true;
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window: WindowId::new(1),
            target: DropTarget::Position { x: 1500, y: 400 },
        });

    let buffer = LogCapture::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new("warn"))
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, || {
        let _ = fx.session.handle(Input::Tick);
    });

    let printed = buffer.text();
    let expected =
        tessera_i18n::Localizer::with_locale("en").text(message_ids::LOG_EVENTS_MOUSE_SWAP_FAILED);
    assert!(
        !expected.starts_with("log-warning-"),
        "the catalog must carry the sentence, got the id back: {expected}"
    );
    assert!(
        printed.contains(&expected),
        "the failed swap must reach the log: {printed:?}"
    );
}
