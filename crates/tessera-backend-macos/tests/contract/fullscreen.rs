// SPDX-License-Identifier: GPL-3.0-or-later
//! Native macOS fullscreen (`AXFullScreen`) behind the shared Real gate.
//!
//! The probe advertises `WindowFullscreen` only while TCC-trusted; the facet
//! serves the native write and the write moves nothing, so a multi-display
//! window keeps its display Space instead of jumping to main.

use super::*;
use tessera_backend::facets::{RequestStatus, WindowStateOutcome};
use tessera_backend::operation::OperationResult;
use tessera_backend_macos::adapter::{MacOsFeatures, macos_supported_operations};

fn trusted_features(trusted: bool) -> MacOsFeatures {
    MacOsFeatures {
        trusted,
        observes: false,
        hotkeys: false,
        pick: false,
        pointer: false,
    }
}

fn fullscreen_window(client: &MockAxClient, id: WindowId) {
    let mut snap = make_test_window(
        id,
        Rect::new(2000, 100, 800, 600).expect("frame"),
        true,
        true,
    );
    snap.settable_attributes.insert(AxAttribute::Fullscreen);
    client.add_window(snap);
}

#[test]
fn the_probe_advertises_fullscreen_only_while_trusted() {
    assert!(
        macos_supported_operations(trusted_features(true))
            .contains(BackendOperation::WindowFullscreen)
    );
    assert!(
        !macos_supported_operations(trusted_features(false))
            .contains(BackendOperation::WindowFullscreen)
    );

    let opened = |trusted| {
        let client = Arc::new(MockAxClient::new());
        client.set_trusted(trusted);
        opened_report(&client)
    };
    let trusted = opened(true);
    assert!(trusted.is_available(BackendOperation::WindowFullscreen));
    assert_eq!(
        trusted.unavailable_reason(BackendOperation::WindowFullscreen),
        None
    );

    let untrusted = opened(false);
    assert!(!untrusted.is_available(BackendOperation::WindowFullscreen));
    assert_eq!(
        untrusted.unavailable_reason(BackendOperation::WindowFullscreen),
        Some(&tessera_backend::UnsupportedReason::PermissionRequired)
    );
}

#[test]
fn entering_fullscreen_writes_axfullscreen_and_moves_nothing() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let win_id = WindowId::new(301);
    fullscreen_window(&client, win_id);
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    let facet = session.window_fullscreen().expect("trusted facet");

    match facet
        .set_fullscreen(win_id, true)
        .expect("fullscreen write returns a judgment")
    {
        OperationResult::Applied { observed, .. } => assert_eq!(
            observed,
            WindowStateOutcome {
                window: win_id,
                status: RequestStatus::Executed,
            }
        ),
        other => panic!("entering fullscreen applies, got {other:?}"),
    }
    assert!(client.window(win_id).expect("window").fullscreen);
    // Per-display routing: the Space owns the window's display, so the write
    // carries no frame relocation (no jump to the main display).
    assert_eq!(
        client.write_history(),
        vec![AxWriteAction::SetFullscreen {
            window: win_id,
            fullscreen: true,
        }]
    );
}

#[test]
fn exiting_fullscreen_clears_axfullscreen() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let win_id = WindowId::new(302);
    fullscreen_window(&client, win_id);
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    let facet = session.window_fullscreen().expect("trusted facet");

    match facet
        .set_fullscreen(win_id, true)
        .expect("enter returns a judgment")
    {
        OperationResult::Applied { .. } => {}
        other => panic!("entering fullscreen applies, got {other:?}"),
    }
    match facet
        .set_fullscreen(win_id, false)
        .expect("exit returns a judgment")
    {
        OperationResult::Applied { observed, .. } => assert_eq!(
            observed,
            WindowStateOutcome {
                window: win_id,
                status: RequestStatus::Executed,
            }
        ),
        other => panic!("exiting fullscreen applies, got {other:?}"),
    }
    assert!(!client.window(win_id).expect("window").fullscreen);
}

#[test]
fn an_unsettable_fullscreen_attribute_is_unsupported_and_writes_nothing() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let win_id = WindowId::new(303);
    // No `Fullscreen` in the settable set: the window offers no native mode.
    client.add_window(make_test_window(
        win_id,
        Rect::new(100, 100, 500, 400).expect("frame"),
        true,
        true,
    ));
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    let facet = session.window_fullscreen().expect("trusted facet");

    assert_eq!(
        facet
            .set_fullscreen(win_id, true)
            .expect("unsupported is a judgment, not an error"),
        OperationResult::Unsupported {
            reason: DiagnosticCode::OperationAbsent,
        }
    );
    assert_eq!(client.write_count(), 0);
}

#[test]
fn fullscreen_without_trust_is_denied_and_writes_nothing() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(false);
    let win_id = WindowId::new(304);
    fullscreen_window(&client, win_id);
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    assert!(session.window_fullscreen().is_none());

    // The capability report names the missing grant instead.
    assert_eq!(
        opened_report(&client).unavailable_reason(BackendOperation::WindowFullscreen),
        Some(&tessera_backend::UnsupportedReason::PermissionRequired)
    );
}
