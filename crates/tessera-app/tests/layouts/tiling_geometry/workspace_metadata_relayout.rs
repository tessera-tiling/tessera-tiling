// SPDX-License-Identifier: GPL-3.0-or-later
//! A window the window manager moves between workspaces, makes sticky or
//! minimizes without changing its frame reaches the session as a lone
//! `WindowMetadataChanged`. The observation compares the window facts itself,
//! so the next tick still re-tiles the others. Root cause of Zed escaping the
//! tiling: its workspace-assignment rule sent it to workspace 1, its own
//! `_NET_ACTIVE_WINDOW` made xfwm4 (`activate_action=bring`) pull it back, and
//! no event asked for a relayout.

#[allow(unused_imports)]
use crate::tiling_geometry::common;

use tessera_backend::{BackendEvent, WindowId};
use tessera_core::WorkspaceId;

use common::{Fixture, expected_tall_frame, fixture_with, snapshot};

const CONFIG: &str = "layouts:\n  - tall\n";

fn tiled_pair() -> Fixture {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    // The fake window manager keeps the frames it applies, as a real one does.
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.tick();
    for id in [1, 2] {
        assert!(
            !fx.session
                .state()
                .window(WindowId::new(id))
                .unwrap()
                .is_floating()
        );
    }
    fx.shared.take();
    fx
}

/// Rewrites window 1 in the inventory and reports it as a metadata change
/// only, with its frame untouched, as the window manager does.
fn change_window_1(fx: &Fixture, edit: impl FnOnce(&mut tessera_backend::WindowInfo)) {
    let mut inventory = fx
        .shared
        .inventory
        .lock()
        .unwrap()
        .take()
        .unwrap_or_else(snapshot);
    edit(
        inventory
            .windows
            .iter_mut()
            .find(|w| w.window == WindowId::new(1))
            .unwrap(),
    );
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowMetadataChanged(WindowId::new(1)));
}

fn requests_frame(log: &[String], window: u64, frame: tessera_core::geometry::Rect) -> bool {
    let expected = format!(
        "geometry:{window}:{},{},{}x{}",
        frame.x(),
        frame.y(),
        frame.width(),
        frame.height()
    );
    log.iter().any(|entry| entry == &expected)
}

#[test]
fn workspace_round_trip_with_unchanged_frame_retiles_the_other_window_and_returns_to_plan() {
    let mut fx = tiled_pair();

    // Window 1 leaves for workspace 1: window 2 takes the whole area.
    change_window_1(&fx, |w| w.membership = WorkspaceId::new(1).into());
    let log = fx.tick();
    assert!(
        requests_frame(&log, 2, expected_tall_frame(&[2], 2)),
        "window 2 must fill the area once window 1 left: {log:?}"
    );

    // The window manager pulls it back to workspace 0 at the same frame.
    change_window_1(&fx, |w| w.membership = WorkspaceId::new(0).into());
    let log = fx.tick();
    assert!(
        requests_frame(&log, 2, expected_tall_frame(&[1, 2], 2)),
        "window 2 must give the area back when window 1 returns: {log:?}"
    );
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .observed
            .membership
            .workspace_or(fx.session.state().workspace)
            .raw(),
        0
    );
}

#[test]
// A sticky window floats, so a lone metadata change that makes it sticky
// frees its tile, and one that clears the flag gives the tile back.
fn becoming_sticky_with_unchanged_frame_retiles_the_other_window_and_unsticking_tiles_it_again() {
    let mut fx = tiled_pair();
    change_window_1(&fx, |w| {
        w.state.sticky = tessera_core::observed::Observed::Known(true);
        w.membership = tessera_core::observed::WindowMembership::All;
    });
    let log = fx.tick();
    assert!(
        requests_frame(&log, 2, expected_tall_frame(&[2], 2)),
        "window 2 must fill the area when window 1 becomes sticky and floats: {log:?}"
    );
    fx.shared.take();

    change_window_1(&fx, |w| {
        w.state.sticky = tessera_core::observed::Observed::Known(false);
        w.membership = WorkspaceId::new(0).into();
    });
    let log = fx.tick();
    assert!(
        log.iter().any(|entry| entry.starts_with("geometry:2:"))
            && requests_frame(&log, 2, expected_tall_frame(&[1, 2], 2)),
        "window 2 must give window 1 its tile back when it stops being sticky: {log:?}"
    );
}

#[test]
fn leaving_the_tiling_with_unchanged_frame_retiles_the_other_window() {
    let mut fx = tiled_pair();
    change_window_1(&fx, |w| {
        w.state.fullscreen = tessera_core::observed::Observed::Known(true)
    });
    let log = fx.tick();
    assert!(
        requests_frame(&log, 2, expected_tall_frame(&[2], 2)),
        "window 2 must fill the area when window 1 stops participating: {log:?}"
    );
}
