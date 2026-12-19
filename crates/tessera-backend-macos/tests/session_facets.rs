// SPDX-License-Identifier: GPL-3.0-or-later
//! Which optional facets the session offers follows what its client and the trust grant declare.

use std::sync::Arc;
use std::time::Duration;

use tessera_backend::WindowId;
use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend::registry::{BackendFactory, SessionDriver, SupportTier};
use tessera_backend_macos::mock::MockAxClient;
use tessera_backend_macos::{MacOsAxFactory, MacOsAxSession};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Point;
use tessera_core::ops::STALE_HOLD_LIMIT;

#[test]
fn geometry_facets_follow_declared_window_move() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(false);
    let session = MacOsAxSession::new(client.clone());
    assert!(session.geometry_request().is_none());
    assert!(session.geometry_submit().is_none());

    client.set_trusted(true);
    assert!(session.geometry_request().is_some());
    assert!(session.geometry_submit().is_none());
}

#[test]
fn state_facets_follow_declared_operations() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(false);
    let session = MacOsAxSession::new(client.clone());
    assert!(session.window_minimize().is_none());
    assert!(session.window_focus_request().is_none());
    assert!(session.window_fullscreen().is_none());
    assert!(session.window_maximize().is_none());

    client.set_trusted(true);
    assert!(session.window_minimize().is_some());
    assert!(session.window_focus_request().is_some());
    assert!(session.window_fullscreen().is_some());
    // The probe never advertises WindowMaximize (no AX capability): facet is always None.
    assert!(session.window_maximize().is_none());
}

#[test]
fn optional_facets_follow_declared_operations() {
    let without_hotkeys = Arc::new(MockAxClient::without_hotkeys());
    let session = MacOsAxSession::new(without_hotkeys);
    assert!(session.hotkey_register().is_none());
    assert!(session.hotkey_unregister().is_none());
    assert!(session.pointer_position().is_none());
    assert!(session.picker().is_none());
    assert!(session.window_focus_read().is_some());
    assert!(session.output_enumeration().is_some());
    assert!(session.output_geometry().is_some());
    assert!(session.inspection().is_some());

    let with_pick = Arc::new(MockAxClient::with_pick());
    with_pick.set_trusted(false);
    let pick_session = MacOsAxSession::new(with_pick.clone());
    assert!(pick_session.picker().is_none());
    with_pick.set_trusted(true);
    assert!(pick_session.picker().is_some());
}

#[test]
fn stale_hold_deadline_follows_the_injected_clock() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let clock = FakeClock::new();
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(clock.clone()));
    let id = WindowId::new(7);
    client.set_window_read_failing(id, true);

    assert!(session.held_windows().contains(&id));
    clock.advance(STALE_HOLD_LIMIT - Duration::from_millis(1));
    assert!(
        session.held_windows().contains(&id),
        "held just before limit"
    );
    clock.advance(Duration::from_millis(1));
    assert!(session.held_windows().is_empty(), "released at the limit");
}

#[test]
fn the_pointer_is_what_the_client_reads_in_output_space() {
    let client = Arc::new(MockAxClient::new());
    client.set_pointer(false, 1500, 400);
    let session = MacOsAxSession::new(client);
    let facet = session.pointer_position().expect("the pointer facet");
    assert_eq!(facet.pointer().expect("a position"), Point::new(1500, 400));
}

#[test]
fn a_display_left_of_and_above_the_origin_gives_negative_coordinates() {
    let client = Arc::new(MockAxClient::new());
    client.set_pointer(false, -300, -20);
    let session = MacOsAxSession::new(client);
    let facet = session.pointer_position().expect("the pointer facet");
    assert_eq!(facet.pointer().expect("a position"), Point::new(-300, -20));
}

#[test]
fn a_client_that_cannot_read_the_pointer_offers_no_facet() {
    let client = Arc::new(MockAxClient::new());
    let session = MacOsAxSession::new(client);
    assert!(session.pointer_position().is_none());
    assert!(!OperationSet::served_by(&session).contains(BackendOperation::PointerRead));
}

#[test]
fn factory_declares_aliases_tier_and_bundle_id() {
    let factory = MacOsAxFactory::new(Arc::new(MockAxClient::new()));
    assert!(factory.aliases().contains(&"ax"));
    assert_eq!(factory.support_tier(), SupportTier::Verified);
    assert_eq!(
        factory.primary_identity_field(),
        tessera_core::IdentityField::BundleId
    );
}

#[test]
fn session_application_name_resolves_injected_executable_name() {
    let client = Arc::new(MockAxClient::new());
    client.set_executable_path(42, "/Applications/kitty.app/Contents/MacOS/kitty");
    let session = MacOsAxSession::new(Arc::clone(&client));
    assert_eq!(
        tessera_backend::facets::ApplicationName::executable_name(&session, 42).as_deref(),
        Some("kitty")
    );
    assert_eq!(
        tessera_backend::facets::ApplicationName::executable_name(&session, u32::MAX - 1),
        None
    );
}

/// `proc_pidpath` needs no Accessibility grant; it stays the native lookup regression.
#[cfg(target_os = "macos")]
#[test]
fn native_executable_path_reads_current_process() {
    let path =
        tessera_backend_macos::executable_path(std::process::id()).expect("current process path");
    assert!(!path.is_empty());
    assert!(tessera_backend::facets::executable_name(&path).is_some());
}
