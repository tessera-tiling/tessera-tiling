// SPDX-License-Identifier: GPL-3.0-or-later
//! The `WindowStacking` port: it answers whether the session can keep a window above at all,
//! reports the outcome the session showed (never a silent success), asks nothing for a surface
//! that declares `Normal`, and a provider names only the surface and its window.

use std::rc::Rc;

use tessera_core::layout::WindowId;
use tessera_ui::stacking::{StackingOutcome, WindowStacking};
use tessera_ui::toolkit::id::Surface;
use tessera_ui_test_support::adapters::RecordingStacking;

const WINDOW: Option<WindowId> = Some(WindowId::new(0x40_0001));

/// The contract every port keeps: a session that cannot keep a window above answers
/// `Unsupported` for every window and every surface that asks; a surface that declares
/// `Normal` is applied without the session.
fn assert_port_contract(port: &dyn WindowStacking) {
    for window in [WINDOW, None] {
        assert_eq!(
            port.apply(Surface::Preferences, window),
            StackingOutcome::Applied,
            "a Normal surface stacks like any window"
        );
        if !port.supports_above() {
            assert_eq!(port.keep_above(window), StackingOutcome::Unsupported);
            assert_eq!(
                port.apply(Surface::Hud, window),
                StackingOutcome::Unsupported
            );
        }
    }
    assert_eq!(
        port.apply(Surface::Hud, None),
        StackingOutcome::Unsupported,
        "a surface the backend cannot name is unsupported"
    );
}

#[test]
fn every_outcome_the_fake_can_answer_keeps_the_contract() {
    for outcome in [
        StackingOutcome::Applied,
        StackingOutcome::Unsupported,
        StackingOutcome::Unconfirmed,
    ] {
        assert_port_contract(&RecordingStacking::new(outcome));
    }
}

#[test]
fn the_capability_follows_the_session() {
    assert!(RecordingStacking::new(StackingOutcome::Applied).supports_above());
    assert!(RecordingStacking::new(StackingOutcome::Unconfirmed).supports_above());
    assert!(!RecordingStacking::new(StackingOutcome::Unsupported).supports_above());
}

#[test]
fn normal_asks_nothing_of_the_session() {
    let stacking = RecordingStacking::new(StackingOutcome::Unsupported);
    for surface in [
        Surface::Preferences,
        Surface::Tray,
        Surface::Notification,
        Surface::Secondary,
    ] {
        for window in [WINDOW, None] {
            assert_eq!(stacking.apply(surface, window), StackingOutcome::Applied);
        }
    }
    assert_eq!(stacking.calls(), []);
}

#[test]
fn above_reports_what_the_session_showed_for_the_window_named() {
    for outcome in [
        StackingOutcome::Applied,
        StackingOutcome::Unsupported,
        StackingOutcome::Unconfirmed,
    ] {
        let stacking = Rc::new(RecordingStacking::new(outcome));
        let port: Rc<dyn WindowStacking> = stacking.clone();
        assert_eq!(port.apply(Surface::Hud, WINDOW), outcome);
        assert_eq!(stacking.calls(), [WINDOW]);
    }
}
