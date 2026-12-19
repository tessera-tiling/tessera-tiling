// SPDX-License-Identifier: GPL-3.0-or-later
//! The probe against the libadwaita of this machine.
//!
//! `TESSERA_EXPECT_LIBADWAITA` says what the machine has: `present` asserts
//! that the library loads, is new enough and names every item of
//! [`ADW_CONTRACT`]; `absent` asserts that the probe refuses it. Unset, a
//! library that loads must still pass; only one that does not load at all is
//! accepted, and the test prints so.

use tessera_ui::provider::{UiProbe, UiUnavailableReason};
use tessera_ui_adwaita::error::reason;
use tessera_ui_adwaita::platform::loader::SystemLoader;
use tessera_ui_adwaita::platform::requirements::ADW_CONTRACT;
use tessera_ui_adwaita::platform::{DEFAULT_LIBRARY, probe_with};
use tessera_ui_linux_test_support::adwaita::suite_trust;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adw_contract_names_exist_in_the_loaded_library() {
    let probe = probe_with(
        &SystemLoader,
        DEFAULT_LIBRARY,
        &suite_trust(),
        &ADW_CONTRACT,
    );
    match tessera_ui_linux_test_support::adwaita::libadwaita_expected() {
        Some(true) => assert!(
            matches!(probe, UiProbe::Available),
            "libadwaita expected present: {probe:?}"
        ),
        Some(false) => assert!(
            matches!(probe, UiProbe::Unavailable { .. }),
            "libadwaita expected absent: {probe:?}"
        ),
        None => match &probe {
            UiProbe::Available => {}
            UiProbe::Unavailable { reason } => {
                assert!(
                    matches!(
                        reason,
                        UiUnavailableReason::Provider {
                            reason_id: reason::CANNOT_LOAD,
                            ..
                        }
                    ),
                    "a libadwaita that loads must pass the probe: {reason:?}"
                );
                eprintln!("libadwaita is not installed here: {reason:?}");
            }
        },
    }
}

/// The real loader reports the path it was given, not the default one.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_missing_library_path_is_the_reason_the_probe_gives() {
    let probe = probe_with(
        &SystemLoader,
        "/nonexistent/libadwaita-1.so.0",
        &suite_trust(),
        &ADW_CONTRACT,
    );
    let UiProbe::Unavailable { reason } = probe else {
        panic!("a missing library cannot be available");
    };
    let UiUnavailableReason::Provider {
        reason_id: reason::CANNOT_LOAD,
        args,
        ..
    } = reason
    else {
        panic!("a missing library cannot be loaded: {reason:?}");
    };
    assert_eq!(
        args[0],
        ("path", "/nonexistent/libadwaita-1.so.0".to_owned())
    );
    assert!(!args[1].1.is_empty(), "the loader must say why");
}
