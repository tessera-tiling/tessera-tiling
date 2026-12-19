// SPDX-License-Identifier: GPL-3.0-or-later
//! The declared operations equal what the opened session derives.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend_windows::WindowsUser32Session;
use tessera_backend_windows::session::declared_operations;

use tessera_backend_test_support::FakeClock;
use tessera_backend_test_support::contract::derived_capability_violations_of;

use tessera_backend_windows::fake::FakeWin32Client;

/// The declaration is what the opened session's facets derive, with and without a pick.
#[test]
fn the_declaration_equals_what_the_session_facets_derive_with_and_without_a_pick() {
    for picks in [true, false] {
        let client = Arc::new(FakeWin32Client::new());
        client.pick_unsupported.store(!picks, Ordering::SeqCst);
        let session = WindowsUser32Session::new(client, Arc::new(FakeClock::default()));
        let declared = declared_operations(picks);
        assert_eq!(
            derived_capability_violations_of(declared, &session),
            Vec::<String>::new(),
            "picks={picks}"
        );
        assert_eq!(OperationSet::served_by(&session), declared);
        assert_eq!(declared.contains(BackendOperation::WindowPick), picks);
    }
}
