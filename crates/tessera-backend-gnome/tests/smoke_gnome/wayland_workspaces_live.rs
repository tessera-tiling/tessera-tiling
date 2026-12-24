// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The workspace and inspection reads against the shipped `extension.js` loaded into a real
//! headless GNOME Shell: the `gnome-wayland` live session runs `<this test binary>`. Outside that
//! profile the test reports UNRUN and does nothing.
//!
//! The Shell counts and activates workspaces for real: the count and the active index read here
//! are the Shell's, a switch is made through the extension and read again, and the inspection
//! lists the windows and monitors of the very session.

use tessera_backend::BackendOperation;
use tessera_backend::operation::OperationId;
use tessera_backend::registry::BackendFactory;
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_backend_bridge::submit_activate_workspace;
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::doubles::transport::submitted;
use tessera_core::WorkspaceId;
use tessera_core::rules::WindowRuleSet;

use crate::test_env;
use tessera_backend_gnome::doubles::gnome_live;
use tessera_backend_gnome::doubles::gnome_pointer::Pointer;

use gnome_live::{Client, applied, connect, socket, wait_for, window_titled};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shell_counts_and_switches_workspaces_and_the_inspection_lists_the_session() {
    if !test_env::require_profile("wayland_workspaces_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let _shell = gnome_live::ShellState::observe();
    let (mut client, epoch) = connect(&socket());
    let announced = client.announced_operations();
    for op in [
        BackendOperation::WorkspaceEnumerate,
        BackendOperation::WorkspaceObserve,
        BackendOperation::WindowInspect,
        BackendOperation::WorkspaceActivate,
    ] {
        assert!(
            announced.contains(op),
            "the real extension does not announce {op}"
        );
    }

    // A window, so the Shell has a populated workspace and (dynamic workspaces) an empty one.
    let dir = tempfile::tempdir().unwrap();
    Pointer::on_the_first_monitor(dir.path());
    let _window = Client::spawn(&[], dir.path(), "tessera-ws-live");
    window_titled(&mut client, "tessera-ws-live");

    // The workspaces as the Shell counts them: the same count and active index as the snapshot.
    let read = wait_for("at least two workspaces", || {
        let read = client.fetch_workspaces().ok()?;
        (read.workspaces.len() >= 2).then_some(read)
    });
    let snapshot = client.fetch_snapshot().unwrap();
    assert_eq!(read.workspaces.len(), snapshot.workspaces.len());
    assert_eq!(read.active, snapshot.workspace);
    for (position, entry) in read.workspaces.iter().enumerate() {
        assert_eq!(entry.id, WorkspaceId::new(u32::try_from(position).unwrap()));
    }

    // Switch to another workspace through the extension and read the Shell again.
    let from = read.active;
    let to = read
        .workspaces
        .iter()
        .map(|entry| entry.id)
        .find(|id| *id != from)
        .expect("a second workspace");
    applied(
        submitted(&mut client, |t| {
            submit_activate_workspace(t, epoch, OperationId::FIRST, to)
        })
        .unwrap(),
    );
    let after = client.fetch_workspaces().unwrap();
    assert_eq!(
        after.active, to,
        "the Shell reports the workspace it switched to"
    );
    assert_ne!(after.active, from);

    // The adapter facets answer the same through a driver.
    let adapter = GnomeWaylandAdapter::with_client(client);
    let probe = adapter.probe();
    assert!(probe.is_available(), "{probe:?}");
    let driver = adapter.open(&probe).unwrap();
    let facet = driver.workspace_enumeration().expect("workspaces offered");
    assert_eq!(facet.active().unwrap(), to);
    assert!(facet.workspaces().unwrap().len() >= 2);
    // And back, read again: the answer follows the Shell, not a cache.
    applied(
        submitted(&mut adapter.client().lock().unwrap(), |t| {
            submit_activate_workspace(t, epoch, OperationId(2), from)
        })
        .unwrap(),
    );
    assert_eq!(facet.active().unwrap(), from);

    // The inspection: the very window, the Shell's monitors and workspaces, and the Shell itself.
    let inspection = driver.inspection().expect("inspection offered");
    let rules = WindowRuleSet::default();
    let windows = inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .unwrap();
    let ours = windows
        .iter()
        .find(|info| info.title == "tessera-ws-live")
        .unwrap_or_else(|| panic!("the window is not inspected: {windows:?}"));
    assert!(ours.pid.is_some_and(|pid| pid > 0), "{ours:?}");
    assert!(!ours.app_name.is_empty(), "{ours:?}");
    assert!(ours.is_managed, "{ours:?}");
    let environment = inspection.environment().unwrap();
    assert_eq!(environment.current_desktop, Some(from.raw()));
    assert!(environment.desktop_count >= 2, "{environment:?}");
    assert!(
        environment
            .window_manager
            .as_deref()
            .is_some_and(|shell| shell.starts_with("GNOME Shell")),
        "{environment:?}"
    );
    assert!(!environment.monitors.is_empty(), "{environment:?}");
    assert!(environment.monitors.iter().any(|monitor| monitor.primary));
    let apps = inspection.apps(InspectionScope::All, &rules).unwrap();
    assert!(
        apps.iter().any(|app| app.windows.contains(&ours.id)),
        "{apps:?}"
    );
}
