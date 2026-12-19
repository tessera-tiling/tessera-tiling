// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Live Xfwm4 decoration test: hide and restore decorations through `_MOTIF_WM_HINTS`, with the original value kept on the window.
//!
//! It needs the `all` profile of the live-session harness, which starts the private
//! Xvfb, Xfwm4 and D-Bus session the test drives. Run it only through the script:
//!
//! ```text
//! the all live session cargo test -p tessera-backend-x11 --test smoke_x11 live_decorations::
//! ```
//!
//! Outside that profile each test prints `UNRUN` and returns without passing,
//! so no run touches the user's session.
use crate::common;
use crate::decorations_fixture;

use std::time::{Duration, Instant};

use common::wait_for;
use decorations_fixture::*;
use tessera_backend::{Decorations, OperationResult, WindowId};
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt};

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
fn hiding_zeroes_the_frame_extents() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = DecorationFixture::new("hide", None, None);
    let session = decorating_session();
    let decorated = fixture.managed_extents();
    assert!(
        !zero(&decorated),
        "xfwm4 decorates a plain client: every client starts with `HAS_BORDER` \
         (`src/client.h:179-188`, `src/client.c:1701`): {decorated:?}"
    );

    set(&session, fixture.id(), Decorations::Hidden);

    // xfwm4-4.20.0 applies the new hints on PropertyNotify
    // (`src/events.c:1677-1682`) and republishes the extents
    // (`src/client.c:1098-1128`).
    assert!(
        fixture.wait_for_extents(zero),
        "the frame extents never reached zero: {:?}",
        fixture.frame_extents()
    );
    assert_eq!(
        fixture.motif_wm_hints(),
        Some((fixture.motif_wm_hints, 32, HIDDEN_MOTIF_HINTS.to_vec()))
    );
    assert!(
        fixture.saved_motif_wm_hints().is_some(),
        "the original is saved on the window before the first change"
    );

    set(&session, fixture.id(), Decorations::Restored);
    assert!(fixture.wait_for_extents(|extents| extents == decorated.as_slice()));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn restoring_a_window_without_original_hints_leaves_no_motif_property() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = DecorationFixture::new("absent", None, None);
    let session = decorating_session();
    let decorated = fixture.managed_extents();
    assert!(!zero(&decorated), "{decorated:?}");
    set(&session, fixture.id(), Decorations::Hidden);
    assert!(fixture.wait_for_extents(zero));

    set(&session, fixture.id(), Decorations::Restored);

    assert_eq!(
        fixture.motif_wm_hints(),
        None,
        "MWM_DECOR_ALL goes away once the frame is back"
    );
    assert_eq!(fixture.saved_motif_wm_hints(), None);
    assert!(
        fixture.wait_for_extents(|extents| extents == decorated.as_slice()),
        "the frame never came back: {:?}",
        fixture.frame_extents()
    );
    // Deleting the hints does not undecorate the window again
    // (`src/client.c:1023-1034` skips a missing property). The change could
    // only come from xfwm4 reading the deleted property, so assert once it has
    // handled every event queued so far.
    common::xfwm4_has_caught_up(&fixture.connection, fixture.root, fixture.window);
    assert_eq!(fixture.frame_extents(), Some(decorated));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn restoring_a_window_with_original_hints_rewrites_them_exactly() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = DecorationFixture::new("original", Some(CLIENT_MOTIF_HINTS), None);
    let session = decorating_session();
    let decorated = fixture.managed_extents();
    assert!(!zero(&decorated), "{decorated:?}");
    let original = fixture.motif_wm_hints();
    assert_eq!(
        original,
        Some((fixture.motif_wm_hints, 32, CLIENT_MOTIF_HINTS.to_vec()))
    );

    set(&session, fixture.id(), Decorations::Hidden);
    // A second hide must keep the first saved value, not save the hidden one.
    set(&session, fixture.id(), Decorations::Hidden);
    assert!(fixture.wait_for_extents(zero));

    set(&session, fixture.id(), Decorations::Restored);

    assert_eq!(fixture.motif_wm_hints(), original);
    assert_eq!(fixture.saved_motif_wm_hints(), None);
    assert!(
        fixture.wait_for_extents(|extents| extents == decorated.as_slice()),
        "the frame never came back: {:?}",
        fixture.frame_extents()
    );
}

/// Hides and restores a window whose original hints xfwm4 does not act on,
/// and checks the frame, the original and the memento come back.
fn assert_restore_brings_the_frame_back(
    name: &str,
    type_: HintsType,
    original: [u32; 5],
    original_type: impl FnOnce(&DecorationFixture) -> Atom,
) {
    let fixture = DecorationFixture::typed(name, Some((type_, original)), None);
    let session = decorating_session();
    let decorated = fixture.managed_extents();
    assert!(
        !zero(&decorated),
        "xfwm4 decorates it: the original sets no border (`src/client.c:1027`): {decorated:?}"
    );
    let expected = Some((original_type(&fixture), 32, original.to_vec()));
    assert_eq!(fixture.motif_wm_hints(), expected);

    set(&session, fixture.id(), Decorations::Hidden);
    assert!(
        fixture.wait_for_extents(zero),
        "the frame extents never reached zero: {:?}",
        fixture.frame_extents()
    );

    set(&session, fixture.id(), Decorations::Restored);

    assert!(
        fixture.wait_for_extents(|extents| extents == decorated.as_slice()),
        "the frame never came back (`src/client.c:1027`, `src/hints.c:119-122`): {:?}",
        fixture.frame_extents()
    );
    assert_eq!(fixture.motif_wm_hints(), expected, "the original, exactly");
    assert_eq!(fixture.saved_motif_wm_hints(), None);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn restoring_a_functions_only_original_brings_the_frame_back() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // `MWM_HINTS_FUNCTIONS` without `MWM_HINTS_DECORATIONS`, as GTK writes
    // for `set_deletable(FALSE)`: xfwm4 never applies the decorations.
    assert_restore_brings_the_frame_back(
        "functions-only",
        HintsType::Motif,
        [0b1, 0b1_1110, 0, 0, 0],
        |fixture| fixture.motif_wm_hints,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn restoring_a_cardinal_typed_original_brings_the_frame_back() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // xfwm4 reads the property only with its own type, so a `CARDINAL`
    // value that would hide the frame is ignored.
    assert_restore_brings_the_frame_back(
        "cardinal",
        HintsType::Cardinal,
        [0b10, 0, 0, 0, 0],
        |_| AtomEnum::CARDINAL.into(),
    );
}

/// What GTK writes for `gtk_window_set_deletable(FALSE)`: `MWM_HINTS_FUNCTIONS`
/// with `MWM_FUNC_ALL | MWM_FUNC_CLOSE`, every function but close
/// (xfwm4-4.20.0 `src/hints.h:45-55`, `src/client.c:1059-1080`).
const NOT_CLOSABLE: [u32; 5] = [0b1, 0b10_0001, 0, 0, 0];

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hiding_keeps_the_functions_the_client_set() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = DecorationFixture::new("not-closable", Some(NOT_CLOSABLE), None);
    let decorated = fixture.managed_extents();
    assert!(!zero(&decorated), "{decorated:?}");
    let hidden_by = decorating_session();

    set(&hidden_by, fixture.id(), Decorations::Hidden);

    assert!(
        fixture.wait_for_extents(zero),
        "the frame extents never reached zero: {:?}",
        fixture.frame_extents()
    );
    // Only the decorations change. On a remap or a restart xfwm4 frames the
    // window with fresh flags and reads the whole value again
    // (`src/client.c:1701`, `:1717`), so the functions must stay for the
    // window to stay unclosable.
    assert_eq!(
        fixture.motif_wm_hints(),
        Some((fixture.motif_wm_hints, 32, vec![0b11, 0b10_0001, 0, 0, 0])),
        "MWM_HINTS_DECORATIONS joins the client's flags, and its functions stay"
    );

    // A session that never saw the hide restores it, as one does after a
    // crash: the hidden value is recognised from the memento alone.
    drop(hidden_by);
    set(&decorating_session(), fixture.id(), Decorations::Restored);

    assert!(
        fixture.wait_for_extents(|extents| extents == decorated.as_slice()),
        "the frame never came back: {:?}",
        fixture.frame_extents()
    );
    assert_eq!(
        fixture.motif_wm_hints(),
        Some((fixture.motif_wm_hints, 32, NOT_CLOSABLE.to_vec())),
        "the original, exactly"
    );
    assert_eq!(fixture.saved_motif_wm_hints(), None);
}

/// Hints a client writes while Tessera has its decorations hidden:
/// functions and decorations, with no border.
const CLIENT_REWRITE: [u32; 5] = [0b11, 0b1000, 0, 0, 0];

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn restore_keeps_hints_a_client_rewrote_while_hidden() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = DecorationFixture::new("rewritten", Some(CLIENT_MOTIF_HINTS), None);
    let session = decorating_session();
    fixture.managed_extents();
    set(&session, fixture.id(), Decorations::Hidden);
    assert!(fixture.wait_for_extents(zero));
    fixture.client_writes_motif_wm_hints(CLIENT_REWRITE);

    set(&session, fixture.id(), Decorations::Restored);

    assert_eq!(
        fixture.motif_wm_hints(),
        Some((fixture.motif_wm_hints, 32, CLIENT_REWRITE.to_vec())),
        "the client's hints are not the stale original"
    );
    assert_eq!(
        fixture.saved_motif_wm_hints(),
        None,
        "the memento is dropped"
    );
}

/// Hints a client writes to decorate itself again while Tessera has its
/// decorations hidden: `MWM_DECOR_ALL`, with functions, which are neither of
/// the two values Tessera writes.
const CLIENT_REDECORATES: [u32; 5] = [0b11, 0b1000, 1, 0, 0];

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_rehide_keeps_the_hints_a_client_rewrote() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = DecorationFixture::new("rehidden", Some(CLIENT_MOTIF_HINTS), None);
    let session = decorating_session();
    let decorated = fixture.managed_extents();
    set(&session, fixture.id(), Decorations::Hidden);
    assert!(fixture.wait_for_extents(zero));
    // The client decorates itself again and the policy hides it again.
    fixture.client_writes_motif_wm_hints(CLIENT_REDECORATES);
    assert!(fixture.wait_for_extents(|extents| extents == decorated.as_slice()));
    set(&session, fixture.id(), Decorations::Hidden);
    assert!(fixture.wait_for_extents(zero));

    set(&session, fixture.id(), Decorations::Restored);

    assert_eq!(
        fixture.motif_wm_hints(),
        Some((fixture.motif_wm_hints, 32, CLIENT_REDECORATES.to_vec())),
        "the client's hints come back, not the original it replaced"
    );
    assert_eq!(fixture.saved_motif_wm_hints(), None);
    assert!(fixture.wait_for_extents(|extents| extents == decorated.as_slice()));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn restore_keeps_hints_a_client_wrote_to_a_window_that_had_none() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = DecorationFixture::new("rewritten-absent", None, None);
    let session = decorating_session();
    fixture.managed_extents();
    set(&session, fixture.id(), Decorations::Hidden);
    assert!(fixture.wait_for_extents(zero));
    fixture.client_writes_motif_wm_hints(CLIENT_REWRITE);

    set(&session, fixture.id(), Decorations::Restored);

    assert_eq!(
        fixture.motif_wm_hints(),
        Some((fixture.motif_wm_hints, 32, CLIENT_REWRITE.to_vec())),
        "the client's hints are not deleted"
    );
    assert_eq!(fixture.saved_motif_wm_hints(), None);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_interrupted_restore_is_finished_by_the_next_one() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // A restore that timed out leaves `MWM_DECOR_ALL` and the memento
    // behind; both are Tessera's own and the next restore cleans them up.
    let fixture = DecorationFixture::new("interrupted", None, None);
    let session = decorating_session();
    let decorated = fixture.managed_extents();
    set(&session, fixture.id(), Decorations::Hidden);
    assert!(fixture.wait_for_extents(zero));
    fixture.client_writes_motif_wm_hints([2, 0, 1, 0, 0]);
    assert!(fixture.wait_for_extents(|extents| extents == decorated.as_slice()));

    set(&session, fixture.id(), Decorations::Restored);

    assert_eq!(fixture.motif_wm_hints(), None);
    assert_eq!(fixture.saved_motif_wm_hints(), None);
    assert_eq!(fixture.frame_extents(), Some(decorated));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn restoring_many_windows_brings_every_frame_back_in_one_pass() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // Shutdown and turning the preference off restore every hidden window
    // at once: `MWM_DECOR_ALL` goes to all of them first, the frames are
    // awaited together, and only then are the hints put back.
    let absent = DecorationFixture::new("batch-absent", None, None);
    let original = DecorationFixture::new("batch-original", Some(CLIENT_MOTIF_HINTS), None);
    let untouched = DecorationFixture::new("batch-untouched", None, None);
    let session = decorating_session();
    let decorated = [absent.managed_extents(), original.managed_extents()];
    untouched.managed_extents();
    let original_hints = original.motif_wm_hints();
    for fixture in [&absent, &original] {
        set(&session, fixture.id(), Decorations::Hidden);
    }
    for fixture in [&absent, &original] {
        assert!(
            fixture.wait_for_extents(zero),
            "{:?}",
            fixture.frame_extents()
        );
    }

    let results = restore_all_settled(&session, &[absent.id(), untouched.id(), original.id()]);

    assert_eq!(results.len(), 3);
    assert!(
        results
            .iter()
            .all(|r| matches!(r, Ok(OperationResult::Applied { .. })))
    );
    assert_eq!(absent.motif_wm_hints(), None);
    assert_eq!(original.motif_wm_hints(), original_hints);
    assert_eq!(
        untouched.motif_wm_hints(),
        None,
        "never hidden, never written"
    );
    for (fixture, decorated) in [&absent, &original].into_iter().zip(&decorated) {
        assert_eq!(fixture.saved_motif_wm_hints(), None);
        assert!(
            fixture.wait_for_extents(|extents| extents == decorated.as_slice()),
            "the frame never came back: {:?}",
            fixture.frame_extents()
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_restore_that_finds_no_frame_keeps_the_memento() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // A fullscreen window keeps zero extents, so the one read of the frame
    // after the write finds none.
    let fixture = DecorationFixture::new("timeout", None, None);
    let session = decorating_session();
    let decorated = fixture.managed_extents();
    set(&session, fixture.id(), Decorations::Hidden);
    assert!(fixture.wait_for_extents(zero));
    fixture.request_fullscreen();
    fixture.wait_for_fullscreen();

    let result = session
        .decorations()
        .expect("decorations facet")
        .set_decorations(fixture.id(), Decorations::Restored);

    assert!(
        matches!(result, Ok(OperationResult::Partial { .. })),
        "{result:?}"
    );
    assert!(
        fixture.saved_motif_wm_hints().is_some(),
        "the memento stays for a later restore"
    );

    // Out of fullscreen, the next restore finishes the cleanup.
    fixture.request_fullscreen_change(0);
    assert!(
        fixture.wait_for_extents(|extents| extents == decorated.as_slice()),
        "the frame never came back: {:?}",
        fixture.frame_extents()
    );
    set(&session, fixture.id(), Decorations::Restored);
    assert_eq!(fixture.motif_wm_hints(), None);
    assert_eq!(fixture.saved_motif_wm_hints(), None);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_interrupted_restore_keeps_the_functions_the_client_set() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // A fullscreen window keeps zero extents, so the restore's first step
    // stays on the window: it must keep the client's functions, or a remap
    // in the meantime makes it closable (`src/client.c:1701`, `:1717`).
    let fixture = DecorationFixture::new("not-closable-timeout", Some(NOT_CLOSABLE), None);
    let session = decorating_session();
    let decorated = fixture.managed_extents();
    set(&session, fixture.id(), Decorations::Hidden);
    assert!(fixture.wait_for_extents(zero));
    fixture.request_fullscreen();
    common::wait_until(
        "xfwm4 to make the fixture fullscreen",
        common::DEADLINE,
        || fixture.is_fullscreen(),
        |fullscreen| *fullscreen,
    );

    let result = session
        .decorations()
        .expect("decorations facet")
        .set_decorations(fixture.id(), Decorations::Restored);

    assert!(
        matches!(result, Ok(OperationResult::Partial { .. })),
        "{result:?}"
    );
    assert_eq!(
        fixture.motif_wm_hints(),
        Some((fixture.motif_wm_hints, 32, vec![0b11, 0b10_0001, 1, 0, 0])),
        "MWM_DECOR_ALL joins the client's flags, and its functions stay"
    );

    // Out of fullscreen, a later session finishes the restore.
    fixture.request_fullscreen_change(0);
    assert!(fixture.wait_for_extents(|extents| extents == decorated.as_slice()));
    set(&decorating_session(), fixture.id(), Decorations::Restored);
    assert_eq!(
        fixture.motif_wm_hints(),
        Some((fixture.motif_wm_hints, 32, NOT_CLOSABLE.to_vec()))
    );
    assert_eq!(fixture.saved_motif_wm_hints(), None);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn restoring_many_windows_reads_every_frame_once_and_never_waits() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // A fullscreen window keeps zero extents however it is decorated
    // (`src/client.h:235-241`), so no frame ever shows for it. Three of them
    // restored together answer `Partial` at once, with the memento kept for
    // the ask that follows a frame; none of them is waited for.
    let fixtures: Vec<DecorationFixture> = (0..3)
        .map(|index| DecorationFixture::new(&format!("batch-fullscreen-{index}"), None, None))
        .collect();
    let session = decorating_session();
    for fixture in &fixtures {
        fixture.managed_extents();
        set(&session, fixture.id(), Decorations::Hidden);
        assert!(fixture.wait_for_extents(zero));
        fixture.request_fullscreen();
    }
    for fixture in &fixtures {
        fixture.wait_for_fullscreen();
    }

    let windows: Vec<WindowId> = fixtures.iter().map(DecorationFixture::id).collect();
    let started = Instant::now();
    let results = session
        .decorations()
        .expect("decorations facet")
        .restore_all(&windows);
    let waited = started.elapsed();

    assert_eq!(results.len(), 3);
    for (fixture, result) in fixtures.iter().zip(&results) {
        assert!(
            matches!(result, Ok(OperationResult::Partial { .. })),
            "a fullscreen window shows no frame yet: {result:?}"
        );
        assert!(
            fixture.saved_motif_wm_hints().is_some(),
            "the memento stays for a later restore"
        );
    }
    assert!(
        waited < NO_FRAME_RESTORE_BOUND,
        "the restore waited for a frame that does not come: {waited:?}"
    );
}

const NO_FRAME_RESTORE_BOUND: Duration = Duration::from_millis(250);

/// A window its client withdrew (an application that went to the tray)
/// has no frame for xfwm4 to show: the restore writes the saved hints back
/// at once, counts the window as restored and drops the memento, instead of
/// answering `Partial` and keeping the memento for a later ask.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_withdrawn_window_gets_its_hints_back_without_waiting_for_a_frame() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let absent = DecorationFixture::new("withdrawn-absent", None, None);
    let original = DecorationFixture::new("withdrawn-original", Some(CLIENT_MOTIF_HINTS), None);
    let session = decorating_session();
    for fixture in [&absent, &original] {
        fixture.managed_extents();
    }
    let original_hints = original.motif_wm_hints();
    for fixture in [&absent, &original] {
        set(&session, fixture.id(), Decorations::Hidden);
        assert!(fixture.saved_motif_wm_hints().is_some(), "hidden first");
        // The client withdraws its window (ICCCM 4.1.4): xfwm4 unmanages it.
        fixture
            .connection
            .unmap_window(fixture.window)
            .expect("unmap")
            .check()
            .expect("unmapped");
        assert!(
            wait_for(common::DEADLINE, || !fixture.is_managed()),
            "xfwm4 still manages the withdrawn window {:#x}",
            fixture.window
        );
    }

    let started = Instant::now();
    let results = session
        .decorations()
        .expect("decorations facet")
        .restore_all(&[absent.id(), original.id()]);
    let elapsed = started.elapsed();

    assert_eq!(results.len(), 2);
    assert!(
        results
            .iter()
            .all(|r| matches!(r, Ok(OperationResult::Applied { .. })))
    );
    assert!(
        elapsed < NO_FRAME_RESTORE_BOUND,
        "the restore waited for a frame a withdrawn window never gets: {elapsed:?}"
    );
    assert_eq!(absent.motif_wm_hints(), None);
    assert_eq!(original.motif_wm_hints(), original_hints);
    for fixture in [&absent, &original] {
        assert_eq!(fixture.saved_motif_wm_hints(), None, "the memento is gone");
    }
}
