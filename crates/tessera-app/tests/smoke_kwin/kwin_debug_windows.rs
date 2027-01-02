// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera debug windows` in a KDE Wayland session lists the windows of the running daemon
//! (the process that serves the KWin endpoint), and reports the absent script when no daemon
//! runs. The daemon is faked: it answers `Inspect` with a fixed snapshot. Runs only inside the
//! private bus of the `dbus` live session.

use std::sync::{Mutex, PoisonError};

use tessera_app::platform::{backend_registry_for, connect_integrations_for};
use tessera_backend::registry::SessionFacts;
use tessera_backend::{BackendError, UnavailableReason, WindowDebugInfo};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_backend_bridge::{WireParent, WireScale, WireWindowType};
use tessera_backend_kwin::protocol::{
    BUS_NAME, KWinInspectReply, KWinOutputDto, KWinSnapshotPage, KWinWindowDto, OBJECT_PATH,
    WindowStateDto, WireRect,
};
use tessera_core::rules::WindowRuleSet;

#[allow(unused_imports)]
use crate::common;
use common::test_env;

/// Both tests use the one well-known name on the one private bus, so they take turns.
static BUS: Mutex<()> = Mutex::new(());

struct FakeDaemon;

#[zbus::interface(name = "app.tesseratiling.Tessera.KWin1")]
impl FakeDaemon {
    fn inspect(&self) -> String {
        let window = |id: u64| KWinWindowDto {
            id,
            window_type: WireWindowType::Normal,
            frame: Some(WireRect::new(10, 20, 640, 480)),
            client_rect: None,
            workspaces: vec![1],
            state: WindowStateDto::default(),
            title: Some(format!("window {id}")),
            app_id: Some("org.example.app".to_owned()),
            output: Some(1),
            pid: Some(4242),
            min_size: None,
            max_size: None,
            parent: WireParent::None,
        };
        let page = KWinSnapshotPage {
            epoch: 1,
            page_index: 0,
            total_pages: 1,
            windows: vec![window(7), window(9)],
            outputs: vec![KWinOutputDto {
                id: 1,
                name: "DP-1".to_owned(),
                geometry: Some(WireRect::new(0, 0, 1920, 1080)),
                work_area: Some(WireRect::new(0, 32, 1920, 1048)),
                scale: Some(WireScale(1.0)),
                primary: true,
            }],
            active_workspace: 1,
            workspaces_count: 3,
            workspace_keys: Vec::new(),
            focused_window: Some(7),
            pointer: None,
        };
        serde_json::to_string(&KWinInspectReply::Pages(vec![page])).expect("encode")
    }
}

fn on_bus() -> bool {
    test_env::require_profile(env!("CARGO_CRATE_NAME"), &["all", "dbus"])
}

fn kde_wayland() -> SessionFacts<'static> {
    SessionFacts::default()
        .with_desktop(Some("KDE"))
        .with_session_type(Some("wayland"))
}

/// What `tessera debug windows` reads in a KDE Wayland session.
fn debug_windows() -> Result<Vec<WindowDebugInfo>, BackendError> {
    tessera_app::platform::use_session_folders();
    connect_integrations_for(kde_wayland()).expect("integrations");
    let session = backend_registry_for(kde_wayland())
        .expect("registry")
        .select_inspection()
        .expect("inspection session");
    session.inspection()?.windows(
        InspectionRequest {
            scope: InspectionScope::ManagedOnly,
            titles: TitleVisibility::Visible,
        },
        &WindowRuleSet::default(),
    )
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn debug_windows_lists_the_windows_of_the_running_daemon() {
    if !on_bus() {
        return;
    }
    let _turn = BUS.lock().unwrap_or_else(PoisonError::into_inner);
    let _daemon = futures_lite::future::block_on(
        zbus::connection::Builder::session()
            .name(BUS_NAME)
            .serve_at(OBJECT_PATH, FakeDaemon)
            .build(),
    )
    .expect("serve the fake daemon");

    let windows = debug_windows().expect("the daemon's windows");
    let titles: Vec<_> = windows.iter().map(|w| w.title.as_str()).collect();
    assert_eq!(titles, ["window 7", "window 9"]);
    assert_eq!(
        windows.iter().map(|window| window.pid).collect::<Vec<_>>(),
        [Some(4242), Some(4242)]
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn debug_windows_without_a_daemon_reports_the_script_absent() {
    if !on_bus() {
        return;
    }
    let _turn = BUS.lock().unwrap_or_else(PoisonError::into_inner);
    match debug_windows() {
        Err(BackendError::UnavailableBackend {
            reason:
                UnavailableReason::IntegrationAbsent {
                    kind: tessera_backend::IntegrationKind::CompositorScript,
                },
            ..
        }) => {}
        other => panic!(
            "expected UnavailableBackend(IntegrationAbsent of the compositor script), got {other:?}"
        ),
    }
}
