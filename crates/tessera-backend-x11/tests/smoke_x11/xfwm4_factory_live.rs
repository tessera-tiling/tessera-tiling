// SPDX-License-Identifier: GPL-3.0-or-later
//! The production `Xfwm4BackendFactory`: which sessions it serves, and that
//! what it declares is what the session it opens exposes.

use tessera_backend_x11::XFWM4_SLUG;
use tessera_backend_x11::Xfwm4BackendFactory;

use crate::common;

static FACTORY: Xfwm4BackendFactory = Xfwm4BackendFactory;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_real_factory_exposes_exactly_what_it_declares() {
    if !common::test_env::require_profile(
        "the_real_factory_exposes_exactly_what_it_declares",
        &["x11", "x11-dummy", "x11-portal", "all"],
    ) {
        return;
    }
    assert_eq!(
        tessera_backend_test_support::contract::factory_declaration_mismatches(&FACTORY)
            .expect("the live xfwm4 session opens"),
        Vec::<String>::new()
    );
}

/// No usable adapter is a typed refusal, never a session: `open` rejects the
/// unavailable probe before touching the display, so no geometry is invented.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_session_with_no_usable_adapter_is_a_typed_unavailable_not_a_driver() {
    use tessera_backend::registry::{BackendError, BackendFactory, Probe, UnavailableReason};

    let probe = Probe::unavailable(UnavailableReason::DisplayConnectionFailed);
    assert!(!probe.is_available());
    assert_eq!(
        probe.reason(),
        Some(&UnavailableReason::DisplayConnectionFailed)
    );
    match FACTORY.open(&probe) {
        Err(BackendError::UnavailableBackend { id, reason }) => {
            assert_eq!(id, XFWM4_SLUG);
            assert_eq!(reason, UnavailableReason::DisplayConnectionFailed);
        }
        Err(other) => panic!("expected UnavailableBackend, got {other:?}"),
        Ok(_) => panic!("expected open to fail without a usable adapter"),
    }
}
