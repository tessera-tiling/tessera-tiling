// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The KWin driver answers the workspace facet from what the script reported in its snapshot
//! (`workspaces_count`, `active_workspace`) and from `workspace_changed`, never from a guess.
//! Runs only inside the private bus of the `dbus` live session.

use std::sync::Arc;

use tessera_backend::capabilities::BackendOperation;
use tessera_backend::registry::{BackendError, BackendFactory};
use tessera_backend_kwin::protocol::{KWinEvent, KWinPush, KWinReply, KWinResponse};
use tessera_backend_kwin::{KWinIpcClient, KWinWaylandAdapter, Timeouts};
use tessera_core::WorkspaceId;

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
fn the_snapshot_count_and_active_desktop_are_read_back() {
    let adapter = adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let probe = adapter.probe();
    assert!(
        probe
            .operations()
            .contains(BackendOperation::WorkspaceEnumerate)
    );
    assert!(
        probe
            .operations()
            .contains(BackendOperation::WorkspaceObserve)
    );
    let driver = adapter.open_inspection().expect("the session");
    let facet = driver
        .workspace_enumeration()
        .expect("an announced script serves workspaces");

    let reply = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, Vec::new()))
    });
    driver.snapshot().expect("the snapshot");
    reply.join().expect("the script thread ends");

    assert_eq!(
        facet.workspaces().expect("workspaces"),
        vec![
            WorkspaceId::new(0),
            WorkspaceId::new(1),
            WorkspaceId::new(2)
        ]
    );
    assert_eq!(facet.active().expect("active"), WorkspaceId::new(0));

    let event = KWinEvent::WorkspaceChanged {
        seq: 1,
        epoch,
        workspace_id: 3,
    };
    assert_eq!(script.push(&KWinPush::Event(event)), KWinReply::Accepted);
    driver.events().expect("events drain");
    assert_eq!(facet.active().expect("active"), WorkspaceId::new(2));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn without_a_snapshot_the_facet_refuses_instead_of_inventing_a_count() {
    let adapter = adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    script.open();
    let driver = adapter.open_inspection().expect("the session");
    let facet = driver
        .workspace_enumeration()
        .expect("an announced script serves workspaces");
    for result in [facet.workspaces().map(|_| ()), facet.active().map(|_| ())] {
        assert!(
            matches!(
                result,
                Err(BackendError::CapabilityUnavailable {
                    operation: BackendOperation::WorkspaceEnumerate,
                    ..
                })
            ),
            "{result:?}"
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_script_that_never_said_hello_serves_no_workspace_facet() {
    let adapter = adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let driver = adapter.open_inspection().expect("the session");
    assert!(driver.workspace_enumeration().is_none());
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reloaded_script_must_report_its_desktops_again() {
    let adapter = adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("the session");
    let reply = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, Vec::new()))
    });
    driver.snapshot().expect("the snapshot");
    reply.join().expect("the script thread ends");
    let facet = driver.workspace_enumeration().expect("the facet");
    assert!(facet.workspaces().is_ok());

    script.open();
    assert!(matches!(
        facet.workspaces(),
        Err(BackendError::CapabilityUnavailable { .. })
    ));
}
