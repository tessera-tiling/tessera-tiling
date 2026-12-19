// SPDX-License-Identifier: GPL-3.0-or-later
//! The runtime probe decides from facts alone and never calls the reactor.

use tessera_ui_platform_windows::shell::probe::{RuntimeFacts, Unavailable, decide};

#[test]
fn an_installed_framework_is_enough_without_the_marker() {
    let facts = RuntimeFacts {
        framework_installed: true,
        ..RuntimeFacts::default()
    };
    assert_eq!(decide(facts), Ok(()));
}

#[test]
fn no_framework_and_no_marker_is_unavailable() {
    assert_eq!(
        decide(RuntimeFacts::default()),
        Err(Unavailable::FrameworkNotInstalled)
    );
}

#[test]
fn the_marker_needs_the_files_beside_the_executable() {
    let marked = RuntimeFacts {
        self_contained_marker: true,
        framework_installed: true,
        ..RuntimeFacts::default()
    };
    assert_eq!(decide(marked), Err(Unavailable::RuntimeFilesMissing));
    assert_eq!(
        decide(RuntimeFacts {
            runtime_beside_exe: true,
            ..marked
        }),
        Ok(())
    );
}
