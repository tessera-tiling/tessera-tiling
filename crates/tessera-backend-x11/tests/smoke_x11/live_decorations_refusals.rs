// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Live Xfwm4 decoration refusal test: windows xfwm4 never decorates, and windows that are gone, are refused with a typed error.
//!
//! It needs the `all` profile of the live-session harness, which starts the private
//! Xvfb, Xfwm4 and D-Bus session the test drives. Run it only through the script:
//!
//! ```text
//! the all live session cargo test -p tessera-backend-x11 --test smoke_x11 live_decorations_refusals::
//! ```
//!
//! Outside that profile each test prints `UNRUN` and returns without passing,
//! so no run touches the user's session.
use crate::common;
use crate::decorations_fixture;

use common::live_window::intern;
use common::wait_for;
use decorations_fixture::*;
use tessera_backend::{BackendError, DecorationRefusal, Decorations, OperationResult};
use x11rb::connection::Connection;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{AtomEnum, ClipOrdering, ConnectionExt, PropMode, Rectangle};
use x11rb::wrapper::ConnectionExt as _;

// ---------------------------------------------------------------------------
// Decorations
//
// Each test creates, decorates and destroys only its own window. In a real
// session, set `TESSERA_LIVE_WORKSPACE` to the index of an empty workspace to
// keep the window off the visible one: xfwm4-4.20.0 honours an initial
// `_NET_WM_DESKTOP` (`src/netwm.c:903-919`).
// ---------------------------------------------------------------------------

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn windows_xfwm4_never_decorates_are_refused() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // xfwm4-4.20.0 clears `HAS_BORDER` by window type for desktop, dock and
    // splash (`src/netwm.c:1237-1241`, `:1251-1254`, `:1325-1328`). The
    // first type xfwm4 knows wins (`src/netwm.c:857-873`): the tooltip
    // type before the dock is skipped.
    for (name, types) in [
        ("desktop", &["_NET_WM_WINDOW_TYPE_DESKTOP"][..]),
        (
            "dock",
            &["_NET_WM_WINDOW_TYPE_TOOLTIP", "_NET_WM_WINDOW_TYPE_DOCK"][..],
        ),
        ("splash", &["_NET_WM_WINDOW_TYPE_SPLASH"][..]),
    ] {
        let fixture = DecorationFixture::with_setup(name, None, None, |connection, window| {
            set_atoms(connection, window, "_NET_WM_WINDOW_TYPE", types);
        });
        let session = decorating_session();
        let undecorated = fixture.managed_extents();
        assert!(zero(&undecorated), "{name}: {undecorated:?}");

        let error = session
            .decorations()
            .expect("decorations facet")
            .set_decorations(fixture.id(), Decorations::Hidden)
            .expect_err("xfwm4 never decorates this window type");
        assert_eq!(
            error,
            BackendError::DecorationsRefused {
                window: fixture.id(),
                reason: DecorationRefusal::WindowType,
            },
            "{name}"
        );
        assert_eq!(
            fixture.motif_wm_hints(),
            None,
            "{name}: nothing was written"
        );
        assert_eq!(fixture.saved_motif_wm_hints(), None);

        // Restoring adds no frame to a window Tessera never hid.
        set(&session, fixture.id(), Decorations::Restored);
        assert_eq!(fixture.motif_wm_hints(), None);
        common::xfwm4_has_caught_up(&fixture.connection, fixture.root, fixture.window);
        assert_eq!(fixture.frame_extents(), Some(undecorated), "{name}");
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn restoring_a_destroyed_window_reports_window_gone() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = DecorationFixture::new("gone", None, None);
    let session = decorating_session();
    fixture.managed_extents();
    set(&session, fixture.id(), Decorations::Hidden);
    assert!(fixture.wait_for_extents(zero));
    fixture.destroy();

    let result = session
        .decorations()
        .expect("decorations facet")
        .set_decorations(fixture.id(), Decorations::Restored);

    assert_eq!(
        result,
        Err(BackendError::WindowGone {
            window: fixture.id()
        })
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_destroyed_mid_restore_reports_window_gone() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // A fullscreen window keeps zero extents, so the restore finds no frame
    // and answers `Partial`; the window is destroyed before the ask that
    // would finish it.
    let fixture = DecorationFixture::new("gone-mid-restore", None, None);
    let session = decorating_session();
    fixture.managed_extents();
    set(&session, fixture.id(), Decorations::Hidden);
    assert!(fixture.wait_for_extents(zero));
    fixture.request_fullscreen();
    fixture.wait_for_fullscreen();

    let decorations = session.decorations().expect("decorations facet");
    let first = decorations.set_decorations(fixture.id(), Decorations::Restored);
    assert!(
        matches!(first, Ok(OperationResult::Partial { .. })),
        "{first:?}"
    );
    fixture.destroy();

    assert_eq!(
        decorations.set_decorations(fixture.id(), Decorations::Restored),
        Err(BackendError::WindowGone {
            window: fixture.id()
        })
    );
}

/// Asks to hide the decorations of a window the adapter must refuse, and
/// checks it wrote nothing.
fn assert_refused(fixture: &DecorationFixture, reason: DecorationRefusal) {
    let session = decorating_session();
    let error = session
        .decorations()
        .expect("decorations facet")
        .set_decorations(fixture.id(), Decorations::Hidden)
        .expect_err("the adapter refuses this window");
    assert_eq!(
        error,
        BackendError::DecorationsRefused {
            window: fixture.id(),
            reason,
        }
    );
    assert_eq!(fixture.motif_wm_hints(), None, "nothing was written");
    assert_eq!(fixture.saved_motif_wm_hints(), None);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn fullscreen_windows_are_refused_with_a_typed_error() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // An initial `_NET_WM_STATE_FULLSCREEN`, set before the map.
    let fixture = DecorationFixture::with_setup("fullscreen", None, None, |connection, window| {
        set_atoms(
            connection,
            window,
            "_NET_WM_STATE",
            &["_NET_WM_STATE_FULLSCREEN"],
        );
    });
    fixture.managed_extents();
    assert_refused(&fixture, DecorationRefusal::Fullscreen);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn shaped_windows_are_refused_with_a_typed_error() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // xfwm4 never changes the decorations of a shaped window
    // (`src/client.c:1027-1029`).
    let fixture = DecorationFixture::with_setup("shaped", None, None, |connection, window| {
        connection
            .shape_rectangles(
                SO::SET,
                SK::BOUNDING,
                ClipOrdering::UNSORTED,
                window,
                0,
                0,
                &[Rectangle {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                }],
            )
            .expect("shape the window");
    });
    assert!(
        wait_for(common::DEADLINE, || fixture.is_managed()),
        "xfwm4 never managed the shaped window"
    );
    assert_refused(&fixture, DecorationRefusal::Shaped);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hiding_a_window_xfwm4_does_not_manage_reports_window_gone() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // The client withdrew the window: it still exists, but xfwm4 no longer
    // manages it, and the adapter writes nothing on it.
    let fixture = DecorationFixture::new("withdrawn", None, None);
    fixture.managed_extents();
    fixture
        .connection
        .unmap_window(fixture.window)
        .expect("unmap");
    fixture.connection.flush().expect("flush");
    assert!(
        wait_for(common::DEADLINE, || !fixture.is_managed()),
        "xfwm4 still manages the withdrawn window"
    );
    let session = decorating_session();

    let result = session
        .decorations()
        .expect("decorations facet")
        .set_decorations(fixture.id(), Decorations::Hidden);

    assert_eq!(
        result,
        Err(BackendError::WindowGone {
            window: fixture.id()
        })
    );
    assert_eq!(fixture.motif_wm_hints(), None, "nothing was written");
    assert_eq!(fixture.saved_motif_wm_hints(), None);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_frame_extents_of_another_type_do_not_refuse_the_window() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // xfwm4 reads `_GTK_FRAME_EXTENTS` only as `CARDINAL` (`src/hints.c:511-513`,
    // `:527`), so it decorates this window and a hide works.
    let fixture =
        DecorationFixture::with_setup("gtk-atom-typed", None, None, |connection, window| {
            connection
                .change_property32(
                    PropMode::REPLACE,
                    window,
                    intern(connection, "_GTK_FRAME_EXTENTS"),
                    AtomEnum::ATOM,
                    &[12, 12, 8, 16],
                )
                .expect("set _GTK_FRAME_EXTENTS");
        });
    let decorated = fixture.managed_extents();
    assert!(!zero(&decorated), "xfwm4 decorates it: {decorated:?}");
    let session = decorating_session();

    set(&session, fixture.id(), Decorations::Hidden);

    assert!(fixture.wait_for_extents(zero));
    set(&session, fixture.id(), Decorations::Restored);
    assert!(fixture.wait_for_extents(|extents| extents == decorated.as_slice()));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn csd_windows_are_refused_with_a_typed_error() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = DecorationFixture::new("csd", None, Some([12, 12, 8, 16]));
    let session = decorating_session();
    fixture.managed_extents();

    let error = session
        .decorations()
        .expect("decorations facet")
        .set_decorations(fixture.id(), Decorations::Hidden)
        .expect_err("a client-side decorated window keeps its own title bar");

    assert_eq!(
        error,
        BackendError::DecorationsRefused {
            window: fixture.id(),
            reason: DecorationRefusal::ClientSide,
        }
    );
    assert_eq!(fixture.motif_wm_hints(), None, "nothing was written");
    assert_eq!(fixture.saved_motif_wm_hints(), None);

    // Restoring a window Tessera never hid leaves it as it is.
    set(&session, fixture.id(), Decorations::Restored);
    assert_eq!(fixture.motif_wm_hints(), None);
}
