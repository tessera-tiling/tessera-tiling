// SPDX-License-Identifier: GPL-3.0-or-later
//! The minimum size a window declares (`WM_NORMAL_HINTS`, plus its frame
//! extents) reaches the layout solver as a constraint from the first tile, and
//! the frames reach the screen in an order that never overlaps them, even when
//! a client applies a request late.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use std::time::Duration;

use tessera_backend::facets::WindowMetadata;
use tessera_backend::{
    FrameExtents, MaximumClientSize, MinimumClientSize, OutputInfo, Snapshot, WindowId,
};
use tessera_core::commands::Command;
use tessera_core::geometry::Rect;

const GHOSTTY: u64 = 1;
const WATERFOX: u64 = 2;
const THUNAR: u64 = 3;

const GHOSTTY_MINIMUM: MinimumClientSize = MinimumClientSize {
    width: 136,
    height: 126,
};
const WATERFOX_MINIMUM: MinimumClientSize = MinimumClientSize {
    width: 638,
    height: 120,
};
const THUNAR_MINIMUM: MinimumClientSize = MinimumClientSize {
    width: 99,
    height: 98,
};
const SESSION_EXTENTS: FrameExtents = FrameExtents::new(2, 2, 34, 2);

/// Client-area minimums of the owner's session (`xprop WM_NORMAL_HINTS`).
fn declare_minimums(fx: &Fixture) {
    let mut known = fx.shared.metadata.lock().unwrap();
    for (id, minimum_size) in [
        (GHOSTTY, GHOSTTY_MINIMUM),
        (WATERFOX, WATERFOX_MINIMUM),
        (THUNAR, THUNAR_MINIMUM),
    ] {
        known.insert(
            WindowId::new(id),
            WindowMetadata {
                minimum_size: Some(minimum_size),
                ..WindowMetadata::default()
            },
        );
    }
}

/// One 2000x800 output with the three windows at `frames`, decorated with the
/// frame extents of the owner's session (2/2/34/2).
fn session_inventory(frames: [Rect; 3]) -> Snapshot {
    let mut inventory = snapshot();
    inventory.screen = rect(0, 0, 2000, 800);
    inventory.outputs = vec![OutputInfo {
        identity: None,
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        output: SCREEN_A,
        name: "A".into(),
        connector: None,
        frame: Some(rect(0, 0, 2000, 800)),
        primary: true,
        connected: true,
    }];
    inventory.windows = (1..=3u64)
        .zip(frames)
        .map(|(id, frame)| {
            let mut info = window(id, SCREEN_A, frame);
            info.extents = Some(SESSION_EXTENTS);
            info
        })
        .collect();
    inventory
}
fn observed(fx: &Fixture) -> Vec<(u64, Rect)> {
    let inventory = fx.shared.inventory.lock().unwrap();
    inventory
        .as_ref()
        .expect("the test sets the inventory")
        .windows
        .iter()
        .map(|info| (info.window.raw(), info.frame))
        .collect()
}

fn overlap_area(first: Rect, second: Rect) -> u64 {
    first.intersection(second).map_or(0, |shared| {
        u64::from(shared.width()) * u64::from(shared.height())
    })
}

/// Every pair of observed frames that overlap, with the shared area.
fn observed_overlaps(fx: &Fixture) -> Vec<(u64, u64, u64)> {
    let frames = observed(fx);
    let mut found = Vec::new();
    for (index, (first, first_frame)) in frames.iter().enumerate() {
        for (second, second_frame) in frames.iter().skip(index + 1) {
            let area = overlap_area(*first_frame, *second_frame);
            if area > 0 {
                found.push((*first, *second, area));
            }
        }
    }
    found
}

/// A middle window whose declared minimum is wider than the column it would
/// get keeps that minimum from the first tile: no clamp has to teach it.
#[test]
fn a_declared_minimum_floors_the_middle_window_from_the_first_tile() {
    let mut fx = fixture_with(
        "layouts:\n  - column\n",
        Some(session_inventory([
            rect(0, 0, 1000, 800),
            rect(1000, 0, 500, 800),
            rect(1500, 0, 500, 800),
        ])),
    );
    declare_minimums(&fx);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.5),
    ))
    .map(drop)
    .unwrap();
    for _ in 0..4 {
        fx.session.handle(Input::Tick).result.unwrap();
    }

    let frames = observed(&fx);
    for (id, minimum) in [
        (GHOSTTY, GHOSTTY_MINIMUM),
        (WATERFOX, WATERFOX_MINIMUM),
        (THUNAR, THUNAR_MINIMUM),
    ] {
        let (_, frame) = frames[id as usize - 1];
        assert!(
            frame.width() >= minimum.width + SESSION_EXTENTS.horizontal()
                && frame.height() >= minimum.height + SESSION_EXTENTS.vertical(),
            "window {id} minimum {:?} plus extents {SESSION_EXTENTS:?}, got {frame:?}",
            (minimum.width, minimum.height)
        );
    }
    assert_eq!(observed_overlaps(&fx), vec![], "{frames:?}");
}

/// A client that applies the request late (Waterfox, about a second): the
/// frames that stay on screen must never overlap while it catches up, so a
/// request that would land on a window's observed frame waits for it to leave.
#[test]
fn a_late_client_never_shows_overlapping_frames_after_a_plane_jump() {
    let mut fx = fixture_with(
        "layouts:\n  - column\n",
        Some(session_inventory([
            rect(0, 0, 200, 800),
            rect(200, 0, 900, 800),
            rect(1100, 0, 900, 800),
        ])),
    );
    let clock = fx.manual_clock();
    declare_minimums(&fx);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.1),
    ))
    .map(drop)
    .unwrap();
    for _ in 0..4 {
        fx.session.handle(Input::Tick).result.unwrap();
        clock.advance(Duration::from_millis(100));
    }
    assert_eq!(observed_overlaps(&fx), vec![], "{:?}", observed(&fx));

    // From now on Waterfox lands every request a second late.
    fx.shared
        .apply_delay
        .lock()
        .unwrap()
        .insert(WindowId::new(WATERFOX), Duration::from_secs(1));
    // A first jump shows the conciliator that Waterfox lands late (frames may
    // overlap while it learns); the plane then jumps again.
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.3),
    ))
    .map(drop)
    .unwrap();
    for _ in 0..40 {
        fx.session.handle(Input::Tick).result.unwrap();
        clock.advance(Duration::from_millis(100));
    }
    assert_eq!(observed_overlaps(&fx), vec![], "{:?}", observed(&fx));
    // The plane jumps: the main column grows well past where it stands.
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.5),
    ))
    .map(drop)
    .unwrap();

    let mut worst = Vec::new();
    for tick in 0..60 {
        fx.session.handle(Input::Tick).result.unwrap();
        let overlaps = observed_overlaps(&fx);
        if !overlaps.is_empty() {
            worst.push((tick, overlaps, observed(&fx)));
        }
        clock.advance(Duration::from_millis(100));
    }
    assert!(
        worst.is_empty(),
        "observed frames overlapped (tick, pairs, frames): {:?}",
        worst.first()
    );
    // And the plane was still reached: the main column left its 200 px (the
    // floors of its neighbours cap how far it grows).
    let frames = observed(&fx);
    assert!(frames[0].1.width() > 800, "{frames:?}");
}

#[test]
fn a_declared_maximum_caps_first_placement_and_removal_expands_again() {
    let mut inventory = session_inventory([
        rect(0, 0, 1000, 800),
        rect(1000, 0, 1000, 800),
        rect(0, 0, 1, 1),
    ]);
    inventory.windows.truncate(2);

    let mut fx = fixture_with("layouts:\n  - column\n", Some(inventory));
    {
        let mut known = fx.shared.metadata.lock().unwrap();
        known.insert(
            WindowId::new(1),
            WindowMetadata {
                maximum_size: Some(MaximumClientSize {
                    width: 600,
                    height: 0,
                }),
                ..WindowMetadata::default()
            },
        );
        known.insert(WindowId::new(2), WindowMetadata::default());
    }
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.5),
    ))
    .map(drop)
    .unwrap();
    for _ in 0..4 {
        fx.session.handle(Input::Tick).result.unwrap();
    }

    let frames = observed(&fx);
    assert_eq!(frames[0].1.width(), 600 + SESSION_EXTENTS.horizontal());
    assert_eq!(frames[0].1.height(), 800);
    assert_eq!(
        frames[1].1.width(),
        2000 - (600 + SESSION_EXTENTS.horizontal())
    );
    assert_eq!(observed_overlaps(&fx), vec![], "{frames:?}");

    {
        let mut known = fx.shared.metadata.lock().unwrap();
        known.insert(WindowId::new(1), WindowMetadata::default());
    }
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(tessera_backend::BackendEvent::WindowMetadataChanged(
            WindowId::new(1),
        ));
    for _ in 0..4 {
        fx.session.handle(Input::Tick).result.unwrap();
    }

    let expanded = observed(&fx);
    assert_eq!(expanded[0].1.width(), 1000);
    assert_eq!(expanded[1].1.width(), 1000);
    assert_eq!(observed_overlaps(&fx), vec![], "{expanded:?}");
}
