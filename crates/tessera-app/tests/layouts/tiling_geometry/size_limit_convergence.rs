// SPDX-License-Identifier: GPL-3.0-or-later
//! A window that cannot take its slot keeps its real size and the neighbour
//! absorbs the rest, whichever way the limit is known: learned from clamps (macOS,
//! which declares nothing) or declared. Limits that cannot fit float the most
//! constrained window with a notice, with the overflow warning preference off.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use tessera_backend::facets::WindowMetadata;
use tessera_backend::{MinimumClientSize, OutputInfo, Snapshot, WindowId};
use tessera_core::commands::Command;
use tessera_core::geometry::Rect;

#[path = "size_limit_convergence/by_height.rs"]
mod by_height;
#[path = "size_limit_convergence/layout_not_kept.rs"]
mod layout_not_kept;
#[path = "size_limit_convergence/provisional_frames.rs"]
mod provisional_frames;
#[path = "size_limit_convergence/readmission.rs"]
mod readmission;
#[path = "size_limit_convergence/refusal_per_monitor.rs"]
mod refusal_per_monitor;
#[path = "size_limit_convergence/refused_command.rs"]
mod refused_command;
#[path = "size_limit_convergence/refused_in_preferences.rs"]
mod refused_in_preferences;
#[path = "size_limit_convergence/refused_size_per_monitor.rs"]
mod refused_size_per_monitor;
#[path = "size_limit_convergence/reorganize_per_monitor.rs"]
mod reorganize_per_monitor;
#[path = "size_limit_convergence/start_beside_a_full_monitor.rs"]
mod start_beside_a_full_monitor;
#[path = "size_limit_convergence/swap_or_flip.rs"]
mod swap_or_flip;
#[path = "size_limit_convergence/swap_to_binary_split.rs"]
mod swap_to_binary_split;
#[path = "size_limit_convergence/user_tiled.rs"]
mod user_tiled;

const AREA: u32 = 1280;
const SETTINGS: u64 = 2;

fn two_windows() -> Snapshot {
    let mut inventory = snapshot();
    inventory.screen = rect(0, 0, AREA, 800);
    inventory.outputs = vec![OutputInfo {
        identity: None,
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        output: SCREEN_A,
        name: "A".into(),
        connector: None,
        frame: Some(rect(0, 0, AREA, 800)),
        primary: true,
        connected: true,
    }];
    inventory.windows = vec![
        window(1, SCREEN_A, rect(0, 0, 640, 800)),
        window(SETTINGS, SCREEN_A, rect(640, 0, 525, 800)),
    ];
    inventory
}

fn frames(fx: &Fixture) -> Vec<Rect> {
    let inventory = fx.shared.inventory.lock().unwrap();
    inventory
        .as_ref()
        .unwrap()
        .windows
        .iter()
        .map(|w| w.frame)
        .collect()
}

fn settle(fx: &mut Fixture) {
    for _ in 0..8 {
        fx.handle(Input::Tick).unwrap();
    }
}

#[test]
fn a_width_fixed_window_that_only_clamps_is_learned_and_the_neighbour_takes_the_rest() {
    let mut fx = fixture_with("layouts:\n  - column\n", Some(two_windows()));
    fx.shared
        .max_widths
        .lock()
        .unwrap()
        .insert(WindowId::new(SETTINGS), 525);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.5),
    ))
    .map(drop)
    .unwrap();
    settle(&mut fx);

    let frames = frames(&fx);
    assert_eq!(frames[1].width(), 525, "{frames:?}");
    assert_eq!(frames[0].width(), AREA - 525, "{frames:?}");
    assert_eq!(
        frames[0].x() + frames[0].width() as i32,
        frames[1].x(),
        "no strip: {frames:?}"
    );
    assert!(
        fx.take_feedback()
            .iter()
            .all(|line| !line.contains("float")),
        "a clamp that converges must not float anything"
    );
}

#[test]
fn limits_that_cannot_fit_float_the_most_constrained_window_with_a_notice() {
    let mut fx = fixture_with("layouts:\n  - column\n", Some(two_windows()));
    {
        let mut known = fx.shared.metadata.lock().unwrap();
        for (id, width, title) in [(1u64, 700u32, "Editor"), (SETTINGS, 800, "Settings")] {
            known.insert(
                WindowId::new(id),
                WindowMetadata {
                    title: title.into(),
                    minimum_size: Some(MinimumClientSize { width, height: 100 }),
                    ..WindowMetadata::default()
                },
            );
        }
    }
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.5),
    ))
    .map(drop)
    .unwrap();
    fx.take_feedback();
    settle(&mut fx);

    let notices = fx.take_feedback().join("\n");
    assert!(
        notices.contains("Settings"),
        "the notice names the window: {notices:?}"
    );
    let frames = frames(&fx);
    assert_eq!(frames[0].width(), AREA, "{frames:?}");
}

fn declare(fx: &Fixture, minimums: &[(u64, u32)]) {
    let mut known = fx.shared.metadata.lock().unwrap();
    for (id, width) in minimums {
        known.insert(
            WindowId::new(*id),
            WindowMetadata {
                title: format!("W{id}"),
                minimum_size: Some(MinimumClientSize {
                    width: *width,
                    height: 100,
                }),
                ..WindowMetadata::default()
            },
        );
    }
}

fn close(fx: &mut Fixture, id: u64) {
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .retain(|w| w.window.raw() != id);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(tessera_backend::BackendEvent::WindowDisappeared(
            WindowId::new(id),
        ));
}

fn floats(fx: &Fixture, id: u64) -> bool {
    fx.session
        .state()
        .window(WindowId::new(id))
        .unwrap()
        .waits_for_space()
}

#[test]
fn a_window_that_floated_for_its_limits_returns_to_the_tiling_when_a_neighbour_closes() {
    let mut fx = fixture_with("layouts:\n  - column\n", Some(two_windows()));
    declare(&fx, &[(1, 700), (SETTINGS, 800)]);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.5),
    ))
    .map(drop)
    .unwrap();
    settle(&mut fx);
    assert!(floats(&fx, SETTINGS), "the most constrained window floats");

    close(&mut fx, 1);
    settle(&mut fx);
    assert!(!floats(&fx, SETTINGS), "it returns once its minimum fits");
    let frames = frames(&fx);
    assert_eq!(frames[0].width(), AREA, "{frames:?}");
}

#[test]
fn a_floated_window_whose_minimum_still_does_not_fit_stays_floating() {
    let mut inventory = two_windows();
    inventory
        .windows
        .push(window(3, SCREEN_A, rect(0, 0, 200, 800)));
    let mut fx = fixture_with("layouts:\n  - column\n", Some(inventory));
    declare(&fx, &[(1, 700), (SETTINGS, 800), (3, 100)]);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.5),
    ))
    .map(drop)
    .unwrap();
    settle(&mut fx);
    assert!(floats(&fx, SETTINGS));

    // Window 3 closes: 700 + 800 still exceeds the area, so nothing returns, and it stays so.
    close(&mut fx, 3);
    for _ in 0..3 {
        settle(&mut fx);
        assert!(floats(&fx, SETTINGS), "no flapping");
    }
}

fn fixed_width_fixture() -> Fixture {
    let area = rect(0, 0, 2000, 534);
    let windows = vec![
        window(1, SCREEN_A, rect(0, 0, 1000, 534)),
        window(SETTINGS, SCREEN_A, rect(1000, 0, 740, 534)),
    ];
    let mut fx = fixture_with(
        "layouts: [column]\nwindow-margins: false\nmouse-resizes-windows: true\n",
        Some(single_output_snapshot(area, windows, 1)),
    );
    fx.shared
        .max_widths
        .lock()
        .unwrap()
        .insert(WindowId::new(SETTINGS), 740);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    assert_eq!(frames(&fx)[1], rect(1260, 0, 740, 534));
    fx
}

fn grow_fixed_width_fixture(fx: &mut Fixture) {
    let area = rect(0, 0, 2000, 1119);
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let inventory = inventory.as_mut().unwrap();
        inventory.screen = area;
        inventory.outputs[0].frame = Some(area);
    }
    fx.shared.work_areas.lock().unwrap().insert(SCREEN_A, area);
    fx.push_event(tessera_backend::BackendEvent::OutputsChanged);
    settle(fx);
}

#[test]
fn fixed_width_window_without_declared_limits_fills_a_taller_tile() {
    let mut fx = fixed_width_fixture();
    grow_fixed_width_fixture(&mut fx);
    assert_eq!(frames(&fx)[1], rect(1260, 0, 740, 1119));
}

#[test]
fn fixed_width_window_drag_clears_a_stale_height_without_a_notice() {
    use tessera_backend::{BackendEvent, GeometryStatus};

    let mut fx = fixed_width_fixture();
    let settings = WindowId::new(SETTINGS);
    fx.shared
        .geometry_answers
        .lock()
        .unwrap()
        .insert(settings, GeometryStatus::Rejected);
    grow_fixed_width_fixture(&mut fx);
    assert_eq!(fx.session.state().maximum_ceiling(settings).height, 534);
    fx.shared.geometry_answers.lock().unwrap().remove(&settings);
    fx.take_feedback();

    let dragged = rect(1260, 0, 740, 831);
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let window = &mut inventory.as_mut().unwrap().windows[1];
        window.frame = dragged;
        window.client = dragged;
    }
    fx.push_event(BackendEvent::WindowResizedByMouse {
        window: settings,
        frame: dragged,
    });
    settle(&mut fx);

    assert_eq!(frames(&fx)[1], rect(1260, 0, 740, 1119));
    assert_eq!(fx.take_feedback(), Vec::<String>::new());
}

#[test]
fn fixed_width_window_outgrows_its_transient_opening_height_without_a_drag() {
    let area = rect(0, 0, 2000, 1119);
    let windows = vec![
        window(1, SCREEN_A, rect(0, 0, 1000, 1119)),
        window(SETTINGS, SCREEN_A, rect(1000, 0, 740, 534)),
    ];
    let mut fx = fixture_with(
        "layouts: [column]\nwindow-margins: false\n",
        Some(single_output_snapshot(area, windows, 1)),
    );
    let settings = WindowId::new(SETTINGS);
    fx.shared.max_widths.lock().unwrap().insert(settings, 740);
    fx.shared.max_heights.lock().unwrap().insert(settings, 534);
    fx.shared
        .clamped_frames
        .lock()
        .unwrap()
        .insert(settings, rect(1260, 292, 740, 534));
    *fx.shared.apply_frames.lock().unwrap() = true;
    let clock = fx.manual_clock();
    fx.handle(Input::Start).unwrap();
    fx.handle(Input::Tick).unwrap();
    assert_eq!(frames(&fx)[1], rect(1260, 292, 740, 534));
    assert_eq!(fx.session.state().maximum_ceiling(settings).height, 0);

    fx.shared.max_heights.lock().unwrap().remove(&settings);
    fx.shared.clamped_frames.lock().unwrap().remove(&settings);
    for _ in 0..5 {
        clock.advance(std::time::Duration::from_secs(1));
        settle(&mut fx);
    }

    assert_eq!(frames(&fx)[1], rect(1260, 0, 740, 1119));
}

#[test]
fn a_confirmed_learned_height_is_rechecked_on_a_user_retile_or_larger_read() {
    use tessera_backend::BackendEvent;
    for later_read in [false, true] {
        let mut fx = fixed_width_fixture();
        let settings = WindowId::new(SETTINGS);
        let clock = fx.manual_clock();
        fx.shared.max_heights.lock().unwrap().insert(settings, 534);
        grow_fixed_width_fixture(&mut fx);
        for _ in 0..4 {
            clock.advance(std::time::Duration::from_secs(1));
            settle(&mut fx);
        }
        assert_eq!(fx.session.state().maximum_ceiling(settings).height, 534);
        fx.shared.max_heights.lock().unwrap().remove(&settings);
        if later_read {
            let taller = rect(1260, 0, 740, 831);
            {
                let mut inventory = fx.shared.inventory.lock().unwrap();
                let window = &mut inventory.as_mut().unwrap().windows[1];
                window.frame = taller;
                window.client = taller;
            }
            fx.push_event(BackendEvent::WindowFrameChanged {
                window: settings,
                frame: taller,
            });
        } else {
            fx.handle(Input::Command(Command::ReevaluateWindows))
                .unwrap();
        }
        for _ in 0..4 {
            clock.advance(std::time::Duration::from_secs(1));
            settle(&mut fx);
        }
        assert_eq!(
            frames(&fx)[1],
            rect(1260, 0, 740, 1119),
            "later read: {later_read}"
        );
        assert_eq!(fx.session.state().maximum_ceiling(settings).height, 0);
    }
}

#[test]
fn a_window_that_never_corroborates_the_reply_exhausts_its_retry_budget() {
    use std::time::Duration;
    let mut fx = fixed_width_fixture();
    let settings = WindowId::new(SETTINGS);
    let clock = fx.manual_clock();
    // The backend reports a clamp, but no subsequent inventory sees it land.
    *fx.shared.apply_frames.lock().unwrap() = false;
    fx.shared.max_heights.lock().unwrap().insert(settings, 534);
    fx.shared
        .clamped_frames
        .lock()
        .unwrap()
        .insert(settings, rect(1260, 12, 740, 534));
    fx.shared.take();
    grow_fixed_width_fixture(&mut fx);
    for _ in 0..20 {
        clock.advance(Duration::from_secs(1));
        settle(&mut fx);
    }
    let prefix = format!("geometry:{}:", settings.raw());
    let count = |log: Vec<String>| log.iter().filter(|line| line.starts_with(&prefix)).count();
    let attempts = count(fx.shared.take());
    assert!(attempts > 0 && attempts <= 5, "{attempts} resize attempts");
    assert_eq!(fx.session.state().maximum_ceiling(settings).height, 0);
    for _ in 0..5 {
        clock.advance(Duration::from_secs(1));
        settle(&mut fx);
    }
    assert_eq!(
        count(fx.shared.take()),
        0,
        "unchanged input must not rearm retries"
    );
}

#[test]
fn a_window_that_accepts_the_midpoint_returns_to_its_tile_without_repeated_requests() {
    let area = rect(0, 0, 2000, 800);
    let windows = vec![
        window(1, SCREEN_A, rect(0, 0, 1000, 800)),
        window(SETTINGS, SCREEN_A, rect(1000, 0, 740, 800)),
    ];
    let mut fx = fixture_with(
        "layouts: [column]\nwindow-margins: false\n",
        Some(single_output_snapshot(area, windows, 1)),
    );
    let id = WindowId::new(SETTINGS);
    fx.shared.max_widths.lock().unwrap().insert(id, 740);
    *fx.shared.apply_frames.lock().unwrap() = true;
    let clock = fx.manual_clock();
    fx.handle(Input::Start).unwrap();
    fx.handle(Input::Tick).unwrap();
    assert_eq!(frames(&fx)[1].width(), 740);
    fx.shared.max_widths.lock().unwrap().remove(&id);
    for _ in 0..8 {
        clock.advance(std::time::Duration::from_secs(1));
        settle(&mut fx);
    }
    assert_eq!(fx.session.state().maximum_ceiling(id).width, 0);
    assert_eq!(frames(&fx)[1].width(), 1000);
    fx.shared.take();
    for _ in 0..5 {
        clock.advance(std::time::Duration::from_secs(1));
        settle(&mut fx);
    }
    let prefix = format!("geometry:{}:", id.raw());
    assert!(
        !fx.shared
            .take()
            .iter()
            .any(|line| line.starts_with(&prefix))
    );
}
