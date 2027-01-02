// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! What the extension reports per monitor (connector, primary, work area,
//! exact scale) and which monitor each window is on, as the Rust adapter reads it. The peer is a
//! scripted fake of the extension; nothing here needs a Shell.

use crate::support;
use tessera_backend::IpcFault;
use tessera_backend_bridge::submit_and_observe_geometry;
use tessera_backend_gnome::doubles::transport::submitted;

use std::os::unix::net::UnixStream;
use std::thread;

use support::MockPeerVerifier;
use tessera_backend::facets::{OutputId, WorkAreaSource};
use tessera_backend::operation::OperationId;
use tessera_backend::registry::{BackendFactory, SessionDriver};
use tessera_backend::unknown_output;
use tessera_backend_bridge::{WireRect, WireScale};
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::doubles::dto::{rect as r, window_dto};
use tessera_backend_gnome::doubles::peer::{ack_handshake, ack_response};
use tessera_backend_gnome::error::GnomeIpcError;
use tessera_backend_gnome::protocol::{
    GnomeCommand, GnomeOutputDto, GnomeResponse, GnomeSnapshotPage, GnomeWindowDto,
};
use tessera_backend_gnome::transport::{UnixTransport, read_frame, write_frame};
use tessera_core::geometry::RationalScale;
use tessera_core::layout::WindowId;
use tessera_core::{PhysicalSize, PhysicalUnknown};

/// Primary `DP-1` (1920x1080 at the origin, a 32 px top bar) and `HDMI-1` to its right, at 3/2.
fn two_monitors() -> Vec<GnomeOutputDto> {
    vec![
        GnomeOutputDto {
            connector: "DP-1".into(),
            geometry: WireRect::new(0, 0, 1920, 1080),
            work_area: WireRect::new(0, 32, 1920, 1048),
            scale: WireScale(1.0),
            primary: true,
            spans_workspaces: false,
            size_mm: Some([597, 336]),
        },
        GnomeOutputDto {
            connector: "HDMI-1".into(),
            geometry: WireRect::new(1920, 0, 1280, 720),
            work_area: WireRect::new(1920, 0, 1280, 720),
            scale: WireScale(1.5),
            primary: false,
            spans_workspaces: false,
            size_mm: None,
        },
    ]
}

fn window(id: u64, frame: WireRect, output: Option<&str>) -> GnomeWindowDto {
    GnomeWindowDto {
        frame,
        title: Some(format!("Window {id}")),
        app_id: Some("test.app".into()),
        output: output.map(str::to_owned),
        ..window_dto(id)
    }
}

/// Answers the handshake, then `pages` snapshot-page requests with the same windows and outputs.
fn peer(
    windows: Vec<GnomeWindowDto>,
    outputs: Vec<GnomeOutputDto>,
    pages: usize,
) -> (GnomeWaylandAdapter, thread::JoinHandle<()>) {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
    let server = thread::spawn(move || {
        let epoch = ack_handshake(&mut server_sock, None);
        for _ in 0..pages {
            let req = read_frame(&mut server_sock).expect("read page request");
            assert!(matches!(
                GnomeCommand::from_frame(&req).unwrap().0,
                GnomeCommand::RequestSnapshotPage { page_index: 0, .. }
            ));
            let resp = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
                epoch,
                page_index: 0,
                total_pages: 1,
                windows: windows.clone(),
                outputs: outputs.clone(),
                active_workspace: 0,
                workspaces_count: 1,
                workspace_keys: Vec::new(),
                focused_window: None,
            });
            write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).unwrap();
        }
    });
    let mut client = GnomeIpcClient::new();
    client
        .connect(
            UnixTransport::new(client_sock),
            &MockPeerVerifier { reported_uid: 1000 },
            1000,
        )
        .expect("connect");
    (GnomeWaylandAdapter::with_client(client), server)
}

fn open(adapter: &GnomeWaylandAdapter) -> Box<dyn SessionDriver> {
    adapter.open(&adapter.probe()).expect("connected")
}

/// The monitor is named by its connector, `primary` is the extension's word, and a window
/// carries the monitor it is on, not the first one.
#[test]
fn outputs_carry_connector_primary_and_each_window_its_own_monitor() {
    let on_second = window(2, WireRect::new(2000, 100, 400, 300), Some("HDMI-1"));
    let on_first = window(1, WireRect::new(100, 100, 400, 300), Some("DP-1"));
    let (adapter, server) = peer(vec![on_first, on_second], two_monitors(), 1);
    let snapshot = open(&adapter).snapshot().expect("snapshot");

    let dp = OutputId::from_stable_key("DP-1");
    let hdmi = OutputId::from_stable_key("HDMI-1");
    let names: Vec<_> = snapshot
        .outputs
        .iter()
        .map(|o| {
            (
                o.output,
                o.connector.as_deref().unwrap(),
                o.primary,
                o.frame,
            )
        })
        .collect();
    assert_eq!(
        names,
        vec![
            (dp, "DP-1", true, Some(r(0, 0, 1920, 1080))),
            (hdmi, "HDMI-1", false, Some(r(1920, 0, 1280, 720))),
        ]
    );
    let outputs: Vec<_> = snapshot
        .windows
        .iter()
        .map(|w| (w.window, w.output))
        .collect();
    assert_eq!(
        outputs,
        vec![(WindowId::new(1), Some(dp)), (WindowId::new(2), Some(hdmi))]
    );
    server.join().unwrap();
}

/// The millimetres Mutter reports pass the shared plausibility check against the logical frame
/// and scale: a 27-inch panel is Reported, a monitor without a size is NotProvided, and a zero
/// size (a virtual machine's display) is Implausible.
#[test]
fn physical_size_is_mutters_millimetres_checked_against_the_frame() {
    let mut monitors = two_monitors();
    let mut virtual_display = monitors[1].clone();
    virtual_display.connector = "Virtual-1".into();
    virtual_display.geometry = WireRect::new(3200, 0, 1024, 768);
    virtual_display.work_area = WireRect::new(3200, 0, 1024, 768);
    virtual_display.size_mm = Some([0, 0]);
    monitors.push(virtual_display);
    let (adapter, server) = peer(Vec::new(), monitors, 1);
    let snapshot = open(&adapter).snapshot().expect("snapshot");

    let sizes: Vec<_> = snapshot
        .outputs
        .iter()
        .map(|o| (o.connector.as_deref().unwrap(), o.physical_size))
        .collect();
    assert_eq!(
        sizes,
        vec![
            (
                "DP-1",
                PhysicalSize::Reported {
                    width_mm: 597,
                    height_mm: 336
                }
            ),
            (
                "HDMI-1",
                PhysicalSize::Unknown(PhysicalUnknown::NotProvided)
            ),
            (
                "Virtual-1",
                PhysicalSize::Unknown(PhysicalUnknown::Implausible)
            ),
        ]
    );
    server.join().unwrap();
}

/// A window the extension could not place, or one naming a monitor it did not list, has no
/// output: the adapter never falls back to the first one.
#[test]
fn a_window_without_a_listed_monitor_has_no_output() {
    let unplaced = window(1, WireRect::new(0, 0, 100, 100), None);
    let unknown = window(2, WireRect::new(0, 0, 100, 100), Some("DP-9"));
    let (adapter, server) = peer(vec![unplaced, unknown], two_monitors(), 1);
    let snapshot = open(&adapter).snapshot().expect("snapshot");
    assert!(snapshot.windows.iter().all(|w| w.output.is_none()));
    server.join().unwrap();
}

/// `work_area` is the extension's per-monitor value (the top bar left out), read fresh at
/// each call, and an output the Shell does not list is `unknown_output`.
#[test]
fn work_area_is_the_per_monitor_value_and_an_unknown_output_is_refused() {
    let (adapter, server) = peer(vec![], two_monitors(), 3);
    let driver = open(&adapter);
    let geometry = driver.output_geometry().expect("the OutputGeometry facet");

    let dp = OutputId::from_stable_key("DP-1");
    let hdmi = OutputId::from_stable_key("HDMI-1");
    assert_eq!(geometry.work_area(dp), Ok(r(0, 32, 1920, 1048)));
    assert_eq!(geometry.work_area(hdmi), Ok(r(1920, 0, 1280, 720)));
    let ghost = OutputId::from_stable_key("DP-9");
    assert_eq!(geometry.work_area(ghost), Err(unknown_output(ghost)));
    server.join().unwrap();
}

/// The adapter declares that the Shell does not keep frames out of the struts.
#[test]
fn the_shell_is_declared_not_to_enforce_struts() {
    let (adapter, server) = peer(vec![], two_monitors(), 0);
    let driver = open(&adapter);
    let geometry = driver.output_geometry().expect("the OutputGeometry facet");

    assert_eq!(
        geometry.work_area_source(),
        WorkAreaSource::TesseraComputedFromReservations
    );
    server.join().unwrap();
}

/// The scale is an exact rational, never a float, and differs per monitor.
#[test]
fn scale_is_the_exact_rational_of_each_monitor() {
    let (adapter, server) = peer(vec![], two_monitors(), 3);
    let driver = open(&adapter);
    let geometry = driver.output_geometry().expect("the OutputGeometry facet");

    let dp = OutputId::from_stable_key("DP-1");
    let hdmi = OutputId::from_stable_key("HDMI-1");
    assert_eq!(geometry.scale(dp), Ok(RationalScale::ONE));
    assert_eq!(
        geometry.scale(hdmi),
        Ok(RationalScale::new(3, 2).expect("3/2"))
    );
    let ghost = OutputId::from_stable_key("DP-9");
    assert_eq!(geometry.scale(ghost), Err(unknown_output(ghost)));
    server.join().unwrap();
}

/// A monitor whose scale is not an exact factor cannot be represented: it is left out with a
/// warning instead of being given a scale of 1.
#[test]
fn a_monitor_with_an_invalid_scale_is_left_out() {
    let mut outputs = two_monitors();
    outputs[1].scale = WireScale(1.234_567);
    let (adapter, server) = peer(vec![], outputs, 1);
    let snapshot = open(&adapter).snapshot().expect("snapshot");
    let names: Vec<_> = snapshot
        .outputs
        .iter()
        .map(|o| o.connector.as_deref().unwrap())
        .collect();
    assert_eq!(names, vec!["DP-1"]);
    server.join().unwrap();
}

/// The enumeration facet lists the same monitors, with the connector as the name.
#[test]
fn output_enumeration_lists_the_monitors() {
    let (adapter, server) = peer(vec![], two_monitors(), 1);
    let driver = open(&adapter);
    let outputs = driver
        .output_enumeration()
        .expect("the OutputEnumeration facet")
        .outputs()
        .expect("outputs");
    let names: Vec<_> = outputs
        .iter()
        .map(|o| o.connector.as_deref().unwrap())
        .collect();
    assert_eq!(names, vec!["DP-1", "HDMI-1"]);
    server.join().unwrap();
}

/// Without valid monitors, the snapshot refuses with a typed error; the 1920x1080
/// fallback is never used.
#[test]
fn snapshot_without_valid_monitors_is_refused_as_malformed() {
    let (adapter, server) = peer(vec![], vec![], 1);
    let driver = open(&adapter);
    let err = driver.snapshot().expect_err("no valid monitors must fail");
    assert!(
        matches!(&err, tessera_backend::registry::BackendError::Malformed { property, .. } if property == "snapshot"),
        "expected Malformed snapshot, got {err:?}"
    );
    server.join().unwrap();
}

/// Monitors whose frames cannot build a Rect leave the snapshot with no valid monitors,
/// and that refuses too (no 1920x1080 invented).
#[test]
fn snapshot_with_only_invalid_monitor_frames_is_refused() {
    let invalid = vec![GnomeOutputDto {
        connector: "DP-1".into(),
        geometry: WireRect::new(0, 0, 0, 0),
        work_area: WireRect::new(0, 0, 0, 0),
        scale: WireScale(1.0),
        size_mm: None,
        primary: true,
        spans_workspaces: false,
    }];
    let (adapter, server) = peer(vec![], invalid, 1);
    let driver = open(&adapter);
    let err = driver.snapshot().expect_err("invalid frames must fail");
    assert!(
        matches!(&err, tessera_backend::registry::BackendError::Malformed { property, .. } if property == "snapshot"),
        "expected Malformed snapshot, got {err:?}"
    );
    server.join().unwrap();
}

/// After a failed snapshot (NoValidMonitor), the gate must remain closed
/// (require_resnapshot), refusing mutating geometry requests.
#[test]
fn mutation_after_failed_snapshot_is_refused_because_resnapshot_is_required() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
    let server = thread::spawn(move || {
        let req = read_frame(&mut server_sock).expect("handshake");
        let epoch = match GnomeCommand::from_frame(&req)
            .map(|(command, _)| command)
            .unwrap()
        {
            GnomeCommand::Handshake(mut p) => {
                p.supported_operations =
                    vec!["window_move".to_string(), "window_resize".to_string()];
                let resp = ack_response(p.clone());
                write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).unwrap();
                p.session_epoch
            }
            other => panic!("expected handshake, got {other:?}"),
        };
        let req = read_frame(&mut server_sock).expect("page request");
        assert!(matches!(
            GnomeCommand::from_frame(&req).unwrap().0,
            GnomeCommand::RequestSnapshotPage { .. }
        ));
        let resp = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
            epoch,
            page_index: 0,
            total_pages: 1,
            windows: vec![window(10, WireRect::new(0, 0, 100, 100), None)],
            outputs: vec![],
            active_workspace: 0,
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: None,
        });
        write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).unwrap();
        server_sock
            .set_read_timeout(Some(std::time::Duration::from_millis(300)))
            .unwrap();
        let _ = read_frame(&mut server_sock);
    });
    let mut client = GnomeIpcClient::new();
    client
        .connect(
            UnixTransport::new(client_sock),
            &MockPeerVerifier { reported_uid: 1000 },
            1000,
        )
        .expect("connect");
    let epoch = client.epoch();
    let snap_err = client
        .fetch_snapshot()
        .expect_err("snapshot must fail without outputs");
    assert_eq!(snap_err, GnomeIpcError::NoValidMonitor);

    // The gate must refuse a mutation with ResnapshotRequired.
    let mut_err = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(0, 0, 200, 200),
        )
    })
    .expect_err("mutation must be gated");
    assert_eq!(mut_err, GnomeIpcError::Fault(IpcFault::ResnapshotRequired));
    server.join().unwrap();
}
