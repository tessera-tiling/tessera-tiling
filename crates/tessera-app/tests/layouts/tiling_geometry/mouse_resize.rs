// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless coverage of the pointer-resize path: a mouse resize must become a
//! main-pane ratio, the layout must survive it, and the resized window must
//! not turn floating (which would drop it out of the layout).

use tessera_backend::{BackendEvent, Snapshot, WindowId};
use tessera_config::{RawValue, WORKSPACE_LAYOUTS_KEY, load_config};
use tessera_core::Command;
use tessera_core::layout::LayoutId;

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::mouse::{inventory_of, last_placed};
use common::{Fixture, Input, LogCapture, SCREEN_A as SCREEN, rect, window};

/// Two tiled windows filling the work area side by side, as `column` places
/// them.
fn inventory() -> Snapshot {
    inventory_of(&[rect(0, 0, 1000, 800), rect(1000, 0, 1000, 800)], 2)
}

fn fixture_with(config_text: &str) -> Fixture {
    common::fixture_with(config_text, Some(inventory()))
}

fn fixture() -> Fixture {
    fixture_with("layouts:\n  - column\nmouse-resizes-windows: true\n")
}

/// Width of the frame the backend was asked to place for `window`.
fn placed_width(log: &[String], window: u64) -> Option<u32> {
    last_placed(log, window).map(|frame| frame.width())
}

#[test]
fn mouse_resize_becomes_a_ratio_and_keeps_the_layout() {
    let mut fx = fixture();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
    )))
    .expect("column is selectable");
    assert_eq!(
        fx.session.state().effective(None).layout(),
        LayoutId::Column,
        "startup already selected column; selecting it again must not toggle"
    );
    fx.shared.take();

    // The user drags the boundary 300px to the left: the second window grows
    // to 1300px and the first shrinks to 700px.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowResizedByMouse {
            window: WindowId::new(2),
            frame: rect(700, 0, 1300, 800),
        });
    fx.session
        .handle(Input::Tick)
        .result
        .expect("events reconcile");

    let log = fx.shared.take();
    assert_eq!(
        placed_width(&log, 1),
        Some(700),
        "the first window keeps its slot, resized: {log:?}"
    );
    assert_eq!(
        placed_width(&log, 2),
        Some(1300),
        "the resized window keeps the user's size: {log:?}"
    );
    assert!(
        !fx.session
            .state()
            .window(WindowId::new(2))
            .expect("window")
            .is_floating(),
        "a pointer resize must not turn the window floating"
    );
}

#[test]
fn mouse_resize_without_the_preference_is_ignored() {
    let mut fx = fixture_with("layouts:\n  - column\nmouse-resizes-windows: false\n");
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
    )))
    .expect("column is selectable");
    assert_eq!(
        fx.session.state().effective(None).layout(),
        LayoutId::Column,
        "startup already selected column; selecting it again must not toggle"
    );
    fx.shared.take();

    // The inventory shows the window where the pointer left it: the
    // conciliator corrects what it observes.
    resized_in_inventory(&fx);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowResizedByMouse {
            window: WindowId::new(2),
            frame: rect(700, 0, 1300, 800),
        });
    fx.session
        .handle(Input::Tick)
        .result
        .expect("events reconcile");

    let log = fx.shared.take();
    assert_eq!(
        placed_width(&log, 2),
        Some(1000),
        "without `mouse-resizes-windows` the layout stays: {log:?}"
    );
}

/// Makes the inventory report window 2 at the frame the resize events carry.
fn resized_in_inventory(fx: &Fixture) {
    let mut observed = inventory();
    observed.windows[1].frame = rect(700, 0, 1300, 800);
    observed.windows[1].client = observed.windows[1].frame;
    *fx.shared.inventory.lock().unwrap() = Some(observed);
}

#[test]
fn frame_change_never_alters_the_ratio_even_with_the_preference_on() {
    let mut fx = fixture();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
    )))
    .expect("column is selectable");
    fx.shared.take();

    // A frame change is an observation (Tessera's own request, an Xfwm4 clamp
    // or an app resizing itself). Only `WindowResizedByMouse` models user
    // intent, so the ratio must stay and the layout keeps its slots. The
    // inventory shows the changed frame, which the conciliator corrects.
    resized_in_inventory(&fx);
    fx.push_event(BackendEvent::WindowFrameChanged {
        window: WindowId::new(2),
        frame: rect(700, 0, 1300, 800),
    });
    fx.session
        .handle(Input::Tick)
        .result
        .expect("events reconcile");

    let log = fx.shared.take();
    assert_eq!(
        placed_width(&log, 1),
        None,
        "window 1 already sits in its slot, so it needs no request: {log:?}"
    );
    assert_eq!(
        placed_width(&log, 2),
        Some(1000),
        "a frame change must not move the boundary: {log:?}"
    );
}

#[test]
fn frame_change_does_not_feed_back_into_further_requests() {
    let mut fx = fixture();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
    )))
    .expect("column is selectable");
    fx.shared.take();

    // The window already sits in the requested geometry: the echo of that
    // frame is settled by the first drain and must not keep the loop alive.
    fx.push_event(BackendEvent::WindowFrameChanged {
        window: WindowId::new(2),
        frame: rect(1000, 0, 1000, 800),
    });
    fx.session
        .handle(Input::Tick)
        .result
        .expect("events reconcile");
    fx.shared.take();

    // Quiescent: with no new event the session issues no geometry request.
    fx.session
        .handle(Input::Tick)
        .result
        .expect("idle drain reconciles");
    let log = fx.shared.take();
    assert!(
        log.is_empty(),
        "an idle drain after a frame change must not request geometry: {log:?}"
    );
}

#[test]
fn frame_change_after_a_mouse_resize_keeps_the_user_ratio() {
    let mut fx = fixture();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
    )))
    .expect("column is selectable");
    fx.shared.take();

    fx.push_event(BackendEvent::WindowResizedByMouse {
        window: WindowId::new(2),
        frame: rect(700, 0, 1300, 800),
    });
    fx.session
        .handle(Input::Tick)
        .result
        .expect("events reconcile");
    fx.shared.take();

    // Both windows then settle at another split: the mouse resize stays the
    // only source of the ratio, so the layout asks for 700/1300 again.
    for (id, frame) in [(1, rect(0, 0, 900, 800)), (2, rect(900, 0, 1100, 800))] {
        let window = WindowId::new(id);
        let mut desktop = fx.shared.inventory.lock().unwrap();
        let shown = &mut desktop.get_or_insert_with(common::snapshot).windows;
        let shown = shown
            .iter_mut()
            .find(|shown| shown.window == window)
            .unwrap();
        (shown.frame, shown.client) = (frame, frame);
        drop(desktop);
        fx.push_event(BackendEvent::WindowFrameChanged { window, frame });
    }
    fx.session
        .handle(Input::Tick)
        .result
        .expect("events reconcile");

    let log = fx.shared.take();
    assert_eq!(
        placed_width(&log, 1),
        Some(700),
        "the echo must not rewrite the user's ratio: {log:?}"
    );
    assert_eq!(
        placed_width(&log, 2),
        Some(1300),
        "the echo must not rewrite the user's ratio: {log:?}"
    );
}

/// No window is in front and each monitor has a layout of its own: the primary monitor keeps its
/// ratio.
#[test]
fn a_mouse_resize_without_a_window_in_front_sizes_the_monitor_of_the_window() {
    let mut inventory = common::snapshot();
    inventory.active_window = None;
    inventory.windows[2].frame = rect(1000, 0, 500, 800);
    inventory
        .windows
        .push(window(4, common::SCREEN_B, rect(1500, 0, 500, 800)));
    let mut fx = common::fixture_with(
        "layouts:\n  - tall\nindependent-layouts-per-output: true\nmouse-resizes-windows: true\n",
        Some(inventory),
    );
    let [a, b] = ["A", "B"].map(|name| common::output_id(&fx.session, name));
    let ratio = |fx: &Fixture, output| {
        let effective = fx.session.state().effective(Some(output));
        effective.options.main_pane_ratio
    };
    let before = ratio(&fx, a);

    fx.push_event(BackendEvent::WindowResizedByMouse {
        window: WindowId::new(3),
        frame: rect(1000, 0, 700, 800),
    });
    fx.handle(Input::Tick).expect("events reconcile");

    assert_eq!((ratio(&fx, a), ratio(&fx, b)), (before, 0.7));
}

/// No ratio gives the frame, so the window goes back and the log says so, once for the whole drag.
#[test]
fn a_mouse_resize_whose_ratio_fails_to_apply_is_reported_not_silenced() {
    use tessera_core::model::ArrangementMode;

    let mut fx = fixture();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .expect("arrangement selectable");
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetActiveWindow(None),
    ))
    .map(drop)
    .expect("active window clearable");
    let mut inv = crate::tiling_geometry::common::snapshot();
    inv.active_window = None;
    *fx.shared.inventory.lock().unwrap() = Some(inv);
    fx.session
        .handle(Input::Tick)
        .result
        .expect("confirm active window cleared");
    fx.manual_clock().advance(std::time::Duration::from_secs(2));
    fx.tick();
    fx.shared.take();

    let buffer = LogCapture::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new("warn"))
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, || {
        for frame in [rect(690, 0, 1310, 800), rect(700, 0, 1300, 800)] {
            fx.shared
                .events
                .lock()
                .unwrap()
                .push(BackendEvent::WindowResizedByMouse {
                    window: WindowId::new(2),
                    frame,
                });
            let _ = fx.session.handle(Input::Tick);
        }
    });

    let printed = buffer.text();
    let expected =
        tessera_i18n::Localizer::with_locale("en").text("log-warning-events-mouse-resize-failed");
    assert!(
        !expected.starts_with("log-warning-"),
        "the catalog must carry the sentence, got the id back: {expected}"
    );
    assert!(
        printed.contains(&expected),
        "the failed mouse resize must reach the log: {printed:?}"
    );
    assert_eq!(printed.matches(&expected).count(), 1, "{printed:?}");
}

/// The `bsp-splits` of workspace 0 as the saved file holds them: a user's unreadable entries
/// must stay a mapping of what they wrote.
fn saved_splits(config: &std::path::Path) -> std::collections::BTreeMap<String, RawValue> {
    let (saved, _) = load_config(config).unwrap();
    let RawValue::Mapping(workspaces) = &saved.extra[WORKSPACE_LAYOUTS_KEY] else {
        panic!("workspace layouts must remain a mapping");
    };
    let RawValue::Mapping(workspace) = &workspaces["0"] else {
        panic!("workspace must remain a mapping");
    };
    let RawValue::Mapping(splits) = &workspace["bsp-splits"] else {
        panic!("split positions must remain a mapping");
    };
    splits.clone()
}

/// The split a user wrote that no layout can read.
fn unreadable_split() -> RawValue {
    RawValue::Sequence(vec![RawValue::String("bogus".into())])
}

#[test]
fn automatic_bsp_mirroring_preserves_an_unreadable_split() {
    use tessera_core::commands::Direction;

    let mut fx = fixture_with(
        "per-workspace-layouts: true\nlayouts:\n  - bsp\nmouse-resizes-windows: true\n\
         tessera-workspace-layouts:\n  \"0\":\n    layout: bsp\n    bsp-splits:\n      A: [bogus]\n",
    );
    fx.handle(tessera_app::wiring::Input::Command(Command::Swap(
        Direction::Right,
    )))
    .unwrap();
    let state = fx.session.state();
    let output = state.window(WindowId::new(1)).unwrap().output();
    assert_eq!(
        state.areas[&(state.workspace, output)]
            .bsp
            .as_ref()
            .unwrap()
            .split_ratios(),
        vec![500]
    );
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Bsp,
    )))
    .unwrap();
    fx.write_scheduled_save();

    assert_eq!(saved_splits(&fx.config)["A"], unreadable_split());
}

#[test]
fn a_pointer_resize_refuses_an_unreadable_bsp_split_and_keeps_it() {
    let mut fx = fixture_with(
        "per-workspace-layouts: true\nlayouts:\n  - bsp\nmouse-resizes-windows: true\n\
         tessera-workspace-layouts:\n  \"0\":\n    layout: bsp\n    bsp-splits:\n      A: [bogus]\n",
    );
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowResizedByMouse {
            window: WindowId::new(2),
            frame: rect(700, 0, 1300, 800),
        });
    fx.session.handle(Input::Tick).result.unwrap();
    fx.write_scheduled_save();
    let (saved, _) = load_config(&fx.config).unwrap();
    assert!(!saved.bsp_splits(0).contains_key("A"));
    let text = std::fs::read_to_string(&fx.config).unwrap();
    assert!(text.contains("A: [bogus]"), "{text}");
}

#[test]
fn a_grid_resize_refuses_its_own_unreadable_weight_entry_and_keeps_every_entry() {
    let mut inventory = inventory();
    inventory.windows = vec![
        window(1, SCREEN, rect(0, 0, 1000, 400)),
        window(2, SCREEN, rect(0, 400, 1000, 400)),
        window(3, SCREEN, rect(1000, 0, 1000, 400)),
        window(4, SCREEN, rect(1000, 400, 1000, 400)),
    ];
    let mut fx = common::fixture_with(
        "per-workspace-layouts: true\nlayouts:\n  - grid\nmouse-resizes-windows: true\n\
         tessera-workspace-layouts:\n  \"0\":\n    layout: grid\n    bsp-splits:\n      A: [bogus]\n      A:grid: [bogus]\n",
        Some(inventory),
    );
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowResizedByMouse {
            window: WindowId::new(1),
            frame: rect(0, 0, 1200, 400),
        });
    fx.session.handle(Input::Tick).result.unwrap();
    fx.write_scheduled_save();

    let (saved, _) = load_config(&fx.config).unwrap();
    assert!(!saved.bsp_splits(0).contains_key("A:grid"));
    let splits = saved_splits(&fx.config);
    assert_eq!(splits["A"], unreadable_split());
    assert_eq!(splits["A:grid"], unreadable_split());
}

/// A drag that runs into a window's size limit stops there and says so once.
#[test]
fn a_drag_into_a_fixed_width_window_clamps_and_raises_one_notice() {
    use tessera_backend::MaximumClientSize;
    use tessera_backend::MinimumClientSize;
    use tessera_backend::facets::WindowMetadata;

    let mut fx = fixture();
    {
        let mut known = fx.shared.metadata.lock().unwrap();
        known.insert(
            WindowId::new(1),
            WindowMetadata {
                title: "Settings".into(),
                minimum_size: Some(MinimumClientSize {
                    width: 1000,
                    height: 100,
                }),
                maximum_size: Some(MaximumClientSize {
                    width: 1000,
                    height: 0,
                }),
                ..WindowMetadata::default()
            },
        );
    }
    fx.session.handle(Input::Tick).result.expect("observed");
    fx.take_feedback();
    for _ in 0..2 {
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowResizedByMouse {
                window: WindowId::new(1),
                frame: rect(0, 0, 1400, 800),
            });
        fx.handle(Input::Tick).expect("events reconcile");
    }
    let notices = fx.take_feedback();
    assert_eq!(
        notices
            .iter()
            .filter(|line| line.contains("Settings"))
            .count(),
        1,
        "one notice per gesture: {notices:?}"
    );
}

/// A drag the layout follows is not a loss, and neither is the release that repeats its last step.
#[test]
fn a_mouse_resize_the_layout_follows_reports_nothing() {
    let mut fx = fixture();
    let (_, printed) = tessera_app_test_support::harness::capture_logs("warn", || {
        for _ in 0..2 {
            fx.shared
                .events
                .lock()
                .unwrap()
                .push(BackendEvent::WindowResizedByMouse {
                    window: WindowId::new(2),
                    frame: rect(700, 0, 1300, 800),
                });
            fx.session.handle(Input::Tick).result.unwrap();
        }
    });
    let failed =
        tessera_i18n::Localizer::with_locale("en").text("log-warning-events-mouse-resize-failed");
    assert!(!printed.contains(&failed), "{printed}");
}
#[test]
fn tall_mouse_resize_preserves_observed_minimums() {
    let area = rect(0, 40, 1800, 1129);
    let windows = vec![
        window(1, SCREEN, rect(5, 45, 822, 1119)),
        window(2, SCREEN, rect(832, 45, 963, 600)),
    ];
    let desk = common::single_output_snapshot(area, windows, 1);
    let mut fx = common::fixture_with(
        "layouts: [tall]\nwindow-margins: true\nwindow-margin-size: 5\nmouse-resizes-windows: true\nfloat-small-windows: true\nsmall-window-size: 500\n",
        Some(desk),
    );
    fx.shared
        .min_heights
        .lock()
        .unwrap()
        .insert(WindowId::new(2), 600);
    fx.shared
        .min_widths
        .lock()
        .unwrap()
        .insert(WindowId::new(3), 800);
    fx.shared
        .min_heights
        .lock()
        .unwrap()
        .insert(WindowId::new(3), 500);
    for (id, width, height) in [(2, 0, 600), (3, 800, 500)] {
        fx.shared.metadata.lock().unwrap().insert(
            WindowId::new(id),
            tessera_backend::facets::WindowMetadata {
                minimum_size: Some(tessera_backend::MinimumClientSize { width, height }),
                ..Default::default()
            },
        );
    }
    fx.handle(Input::Command(Command::SetMainPaneRatio(0.55)))
        .unwrap();
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .push(window(3, SCREEN, rect(1000, 605, 800, 600)));
    fx.shared.held.lock().unwrap().insert(WindowId::new(1));
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let window = &mut inventory.as_mut().unwrap().windows[0];
        window.frame = rect(5, 45, 945, 1119);
        window.client = window.frame;
    }
    let report = |fx: &Fixture, label: &str| {
        let inventory = fx.shared.inventory.lock().unwrap();
        for window in &inventory.as_ref().unwrap().windows {
            let id = window.window;
            eprintln!(
                "{label}: window={} frame={:?} minimum={:?} maximum={:?} verdict={:?} waits={:?}",
                id.raw(),
                window.frame,
                fx.session.state().minimum_floor(id),
                fx.session.state().maximum_ceiling(id),
                fx.session.state().placement_class(id),
                fx.session
                    .state()
                    .window(id)
                    .map(|window| window.waits_for_space())
            );
        }
    };
    fx.handle(Input::Tick).unwrap();
    report(&fx, "arrival");
    assert_eq!(fx.session.state().minimum_floor(WindowId::new(1)).width, 0);
    assert_eq!(
        fx.session.state().minimum_floor(WindowId::new(2)).height,
        600
    );
    fx.shared.held.lock().unwrap().remove(&WindowId::new(1));
    fx.push_event(BackendEvent::GeometryReconciled(
        tessera_backend::GeometryOutcome::new(
            WindowId::new(1),
            rect(5, 45, 822, 1119),
            rect(5, 45, 945, 1119),
            tessera_backend::GeometryStatus::Clamped,
        ),
    ));
    fx.handle(Input::Tick).unwrap();
    assert_eq!(fx.session.state().minimum_floor(WindowId::new(1)).width, 0);
    for width in [865, 945, 941, 772] {
        let label = format!("drag-{width}");
        {
            let mut inventory = fx.shared.inventory.lock().unwrap();
            let window = &mut inventory.as_mut().unwrap().windows[0];
            window.frame = rect(5, 45, width, 1119);
            window.client = window.frame;
        }
        fx.push_event(BackendEvent::WindowResizedByMouse {
            window: WindowId::new(1),
            frame: rect(5, 45, width, 1119),
        });
        fx.handle(Input::Tick).unwrap();
        report(&fx, &label);
        for id in [1, 2] {
            assert_eq!(
                fx.session.state().minimum_floor(WindowId::new(id)).width,
                0,
                "{label}: a drag taught window {id} a minimum width"
            );
        }
        let inventory = fx.shared.inventory.lock().unwrap();
        let windows = &inventory.as_ref().unwrap().windows;
        assert!(
            windows[0].frame.width().abs_diff(width) <= 2,
            "{label}: {windows:?}"
        );
        assert_eq!(windows[1].frame.width(), windows[2].frame.width());
        assert!(windows[1].frame.intersection(windows[2].frame).is_none());
    }
    let output = fx
        .session
        .state()
        .window(WindowId::new(1))
        .unwrap()
        .output();
    let before = fx
        .session
        .state()
        .effective(Some(output))
        .options
        .main_pane_ratio;
    let second = fx
        .shared
        .inventory
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .windows[1]
        .frame;
    let dragged = rect(second.x(), second.y(), second.width() + 20, second.height());
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let window = &mut inventory.as_mut().unwrap().windows[1];
        window.frame = dragged;
        window.client = dragged;
    }
    fx.push_event(BackendEvent::WindowResizedByMouse {
        window: WindowId::new(2),
        frame: dragged,
    });
    fx.handle(Input::Tick).unwrap();
    assert_eq!(
        fx.session
            .state()
            .effective(Some(output))
            .options
            .main_pane_ratio,
        before
    );
    assert_eq!(fx.session.state().minimum_floor(WindowId::new(2)).width, 0);
    let inventory = fx.shared.inventory.lock().unwrap();
    let windows = &inventory.as_ref().unwrap().windows;
    assert!(windows[1].frame.intersection(windows[2].frame).is_none());
    assert!(windows.iter().all(|window| window.frame.width() >= 90));
    drop(inventory);
    fx.handle(Input::Command(Command::SetMainPaneRatio(0.461)))
        .unwrap();
    fx.handle(Input::Tick).unwrap();
    report(&fx, "ratio-command");
    let bounds = rect(0, 40, 1800, 1129);
    let inventory = fx.shared.inventory.lock().unwrap();
    let windows = &inventory.as_ref().unwrap().windows;
    assert!(
        windows
            .iter()
            .all(|w| bounds.intersection(w.frame) == Some(w.frame)),
        "frames={windows:?}"
    );
    assert!(
        windows[2].frame.width() >= 800 && windows[2].frame.height() >= 500,
        "frames={windows:?}"
    );
    assert!(
        windows[1].frame.intersection(windows[2].frame).is_none(),
        "frames={windows:?}"
    );
    drop(inventory);
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .retain(|window| window.window != WindowId::new(3));
    fx.push_event(BackendEvent::WindowDisappeared(WindowId::new(3)));
    fx.handle(Input::Tick).unwrap();
    let placements = fx.session.state().placements_for_output(output).unwrap();
    assert_eq!(placements.len(), 2);
    assert!(
        placements
            .iter()
            .all(|placement| placement.frame.height() == 1119)
    );
    assert_eq!(
        fx.session.state().effective(Some(output)).layout(),
        LayoutId::Tall
    );
}
#[test]
fn tall_window_that_grows_after_an_applied_frame_keeps_neighbours_disjoint() {
    let area = rect(0, 40, 1800, 1129);
    let windows = vec![
        window(1, SCREEN, rect(5, 45, 822, 1119)),
        window(2, SCREEN, rect(832, 45, 963, 557)),
    ];
    let desk = common::single_output_snapshot(area, windows, 1);
    let mut fx = common::fixture_with(
        "layouts: [tall]\nwindow-margins: true\nwindow-margin-size: 5\nmouse-resizes-windows: true\nfloat-small-windows: true\nsmall-window-size: 500\n",
        Some(desk),
    );
    let clock = fx.manual_clock();
    fx.handle(Input::Command(Command::SetMainPaneRatio(0.461)))
        .unwrap();
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .push(window(3, SCREEN, rect(832, 605, 963, 557)));
    fx.handle(Input::Tick).unwrap();
    let print = |fx: &Fixture, stage: &str| {
        let inventory = fx.shared.inventory.lock().unwrap();
        for w in &inventory.as_ref().unwrap().windows {
            eprintln!(
                "{stage}: id={} frame={:?} min={:?} max={:?} verdict={:?}",
                w.window.raw(),
                w.frame,
                fx.session.state().minimum_floor(w.window),
                fx.session.state().maximum_ceiling(w.window),
                fx.session.state().placement_class(w.window)
            );
        }
    };
    print(&fx, "accepted");
    clock.advance(std::time::Duration::from_millis(500));
    fx.shared
        .min_widths
        .lock()
        .unwrap()
        .insert(WindowId::new(3), 800);
    fx.shared
        .min_heights
        .lock()
        .unwrap()
        .insert(WindowId::new(3), 600);
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(3),
        tessera_backend::facets::WindowMetadata {
            minimum_size: Some(tessera_backend::MinimumClientSize {
                width: 800,
                height: 600,
            }),
            ..Default::default()
        },
    );
    let grown = {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let w = &mut inventory.as_mut().unwrap().windows[2];
        let frame = rect(w.frame.x(), w.frame.y(), w.frame.width().max(800), 600);
        w.frame = frame;
        w.client = frame;
        frame
    };
    fx.push_event(BackendEvent::WindowFrameChanged {
        window: WindowId::new(3),
        frame: grown,
    });
    fx.handle(Input::Tick).unwrap();
    print(&fx, "grew");
    eprintln!(
        "after first tick: calls={:?}, reconciliation={:?}, orders={:?}",
        fx.shared.take(),
        fx.session.last_reconciliation(),
        fx.session.orders_view()
    );
    for step in 2..=3 {
        clock.advance(std::time::Duration::from_millis(500));
        fx.handle(Input::Tick).unwrap();
        print(&fx, &format!("tick-{step}"));
        eprintln!(
            "tick-{step}: calls={:?}, reconciliation={:?}, orders={:?}",
            fx.shared.take(),
            fx.session.last_reconciliation(),
            fx.session.orders_view()
        );
    }
    let inventory = fx.shared.inventory.lock().unwrap();
    let windows = &inventory.as_ref().unwrap().windows;
    assert!(
        area.intersection(windows[2].frame) == Some(windows[2].frame),
        "frames={windows:?}"
    );
    assert!(
        windows[1].frame.intersection(windows[2].frame).is_none(),
        "frames={windows:?}"
    );
}
