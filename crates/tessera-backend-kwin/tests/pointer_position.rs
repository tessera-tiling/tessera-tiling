// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The KWin driver answers the pointer facet from the first snapshot page the script sends
//! (`pointer`), one exchange per read, and says so when KWin gave no position.
//! Runs only inside the private bus of the `dbus` live session.

use std::sync::Arc;

use tessera_backend::capabilities::BackendOperation;
use tessera_backend::registry::{BackendError, BackendFactory};
use tessera_backend_kwin::protocol::{KWinCommand, KWinResponse};
use tessera_backend_kwin::{KWinIpcClient, KWinWaylandAdapter, Timeouts};
use tessera_core::geometry::Point;

use crate::fake_script;
use crate::origin;

use fake_script::{Script, answer, page, serve_on_bus};
use origin::AdmitOwnerOrigin;

fn adapter() -> KWinWaylandAdapter {
    KWinWaylandAdapter::with_client(Arc::new(KWinIpcClient::with_origin(
        Timeouts::default(),
        Arc::new(AdmitOwnerOrigin),
    )))
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_pointer_is_the_one_the_first_page_carries_read_with_one_exchange() {
    let adapter = adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    assert!(
        adapter
            .probe()
            .operations()
            .contains(BackendOperation::PointerRead)
    );
    let driver = adapter.open_inspection().expect("the session");
    let facet = driver
        .pointer_position()
        .expect("an announced script serves the pointer");

    let reply = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, Vec::new()))
    });
    assert_eq!(facet.pointer().expect("the pointer"), Point::new(1500, 300));
    let commands = reply.join().expect("the script thread ends");
    assert_eq!(
        commands,
        [KWinCommand::RequestSnapshotPage {
            epoch,
            page_index: 0,
            include_workspace_keys: true,
        }]
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_page_without_a_position_is_unavailable_never_a_made_up_point() {
    let adapter = adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("the session");
    let facet = driver.pointer_position().expect("the facet is announced");

    let reply = answer(&script, epoch, 1, move |_| {
        let mut without = page(epoch, 0, 1, Vec::new());
        without.pointer = None;
        KWinResponse::SnapshotPage(without)
    });
    let error = facet.pointer().expect_err("no position was reported");
    reply.join().expect("the script thread ends");
    assert!(
        matches!(
            error,
            BackendError::CapabilityUnavailable {
                operation: BackendOperation::PointerRead,
                ..
            }
        ),
        "{error:?}"
    );
}
