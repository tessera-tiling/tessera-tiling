// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! The GNOME backend passes the whole backend contract: the thin binding of the
//! conformance kit over the scripted fake Shell (no live compositor).

use crate::support;

use std::cell::{Cell, RefCell};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, mpsc};

use support::scripted_peer::ScriptedPeer;
use tessera_backend::facets::WorkAreaSource;
use tessera_backend::timing::BackendTimings;
use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, BackendSlug, CapabilityReport, OperationSet,
    OutputHandle, OutputId, OutputInfo, SessionDriver, SupportProfile, TILING_REQUIRED, WindowId,
};
use tessera_backend_bridge::{WindowStateDto, WireParent, WireParentId, WireRect};
use tessera_backend_gnome::adapter::GNOME_WAYLAND_SLUG;
use tessera_backend_gnome::doubles::dto;
use tessera_backend_gnome::protocol::{
    GnomeCommand, GnomeEvent, GnomeOutputDto, GnomeResponse, GnomeSnapshotPage, GnomeWindowDto,
    Observation, OperationReply,
};
use tessera_backend_gnome::session::GnomeSessionDriver;
use tessera_backend_gnome::transport::{read_frame, write_frame};
use tessera_backend_test_support::FakeClock;
use tessera_backend_test_support::contract::conformance::{
    ConformanceHarness, Fault, Injection, OpenedSession, OutputTransition, Population,
    ReservedEdge, Role, Scenario, TombstoneSession, Unsupported, Waiver, ordinary_window_facts,
    run,
};
use tessera_backend_test_support::contract::monitors::{
    NativeMonitor, listed_monitors, write_kernel_ports,
};
use tessera_backend_test_support::contract::{
    ContractFixture, ContractSubject, NativeFacts, chord,
};
use tessera_core::WorkspaceId;

use tessera_core::geometry::Rect;
use tessera_core::rules::ManageabilityFacts;

/// The opened session, the windows its Shell lists and the Shell's end of the socket, which
/// pushes the events a fault makes.
struct Opened {
    driver: &'static GnomeSessionDriver,
    windows: Windows,
    shell: Shell,
    seq: Cell<u64>,
}

#[derive(Default)]
struct GnomeHarness {
    opened: RefCell<Option<Opened>>,
}

type Windows = Arc<Mutex<Vec<GnomeWindowDto>>>;

/// The Shell's end of a scripted session: a handle on its socket and the epoch it acknowledged.
struct Shell {
    socket: UnixStream,
    epoch: u64,
}

/// The frame the scripted Shell gives window 7 until a placement moves it.
const INITIAL_FRAME: WireRect = WireRect::new(0, 0, 100, 100);

/// The window of each role; the ordinary one is the window the cases move.
const ROLES: [(Role, u64); 7] = [
    (Role::Ordinary, 7),
    (Role::Minimized, 11),
    (Role::Fullscreen, 12),
    (Role::Maximized, 13),
    (Role::OtherWorkspace, 14),
    (Role::Sticky, 15),
    (Role::Transient, 16),
];

/// What the scripted Shell holds for a session over `outputs`: window 7 at its initial frame and
/// no focused window. The Shell serves no pointer, size limits or workspace list.
fn native_facts(outputs: &[GnomeOutputDto]) -> NativeFacts {
    NativeFacts {
        frame: INITIAL_FRAME.to_rect(),
        focused: Some(None),
        pointer: None,
        size_limits: None,
        output_frames: Some(
            outputs
                .iter()
                .filter_map(|output| output.geometry.to_rect())
                .collect(),
        ),
        workspaces: None,
        active_workspace: None,
    }
}

fn managed(frame: WireRect) -> GnomeWindowDto {
    GnomeWindowDto {
        workspace: Some(1),
        title: Some("Window 7".into()),
        app_id: Some("test.app".into()),
        frame,
        ..dto::window_dto(7)
    }
}

/// The window of `role` as the extension lists it: every fact read, off-space always false.
fn role_window(role: Role, id: u64) -> GnomeWindowDto {
    let state = WindowStateDto {
        iconic: Some(role == Role::Minimized),
        fullscreen: Some(role == Role::Fullscreen),
        modal: Some(role == Role::Transient),
        sticky: Some(role == Role::Sticky),
        fixed_size: Some(false),
        maximized: Some(role == Role::Maximized),
    };
    let (frame, output) = match role {
        Role::Ordinary => (INITIAL_FRAME, "DP-1"),
        Role::Fullscreen => (WireRect::new(0, 0, 1920, 1080), "DP-1"),
        Role::Maximized => (WireRect::new(1920, 0, 1920, 1080), "HDMI-1"),
        _ => (WireRect::new(200, 200, 400, 300), "DP-1"),
    };
    GnomeWindowDto {
        workspace: Some(u32::from(role == Role::OtherWorkspace)),
        title: Some(format!("Window {id}")),
        app_id: Some("test.app".into()),
        frame,
        state,
        output: Some(output.to_owned()),
        parent: if role == Role::Transient {
            WireParent::Id(WireParentId::try_from(7).expect("a parent id"))
        } else {
            WireParent::None
        },
        ..dto::window_dto(id)
    }
}

/// A session over a scripted Shell that lists `windows` on `outputs` (the first of two
/// workspaces active), serves the snapshot, the events and the frame placement, and lives for
/// the whole run.
fn scripted_shell(
    outputs: Vec<GnomeOutputDto>,
    windows: Windows,
) -> (&'static GnomeSessionDriver, Shell) {
    scripted_shell_on(outputs, windows, "/no/ports".into())
}

/// [`scripted_shell`] on a computer whose kernel lists its ports in `kernel_ports`.
fn scripted_shell_on(
    outputs: Vec<GnomeOutputDto>,
    windows: Windows,
    kernel_ports: std::path::PathBuf,
) -> (&'static GnomeSessionDriver, Shell) {
    let (shell, opened) = mpsc::channel();
    let (client, _shell) = ScriptedPeer::announcing(
        TILING_REQUIRED
            .into_iter()
            .chain([BackendOperation::WindowFocusRequest])
            .map(|op| op.as_str().to_owned())
            .collect(),
    )
    .connect(move |peer, epoch| {
        let socket = peer.try_clone().expect("the Shell's socket");
        shell.send(Shell { socket, epoch }).expect("the harness");
        // The client dropping its end of the socket ends the loop.
        let mut focused_window = None;
        while let Ok(bytes) = read_frame(peer) {
            let (command, _) = GnomeCommand::from_frame(&bytes).expect("a command");
            let mut listed = windows.lock().expect("the Shell's windows");
            let response = match command {
                GnomeCommand::RequestSnapshotPage { .. } => {
                    GnomeResponse::SnapshotPage(GnomeSnapshotPage {
                        epoch,
                        page_index: 0,
                        total_pages: 1,
                        windows: listed.clone(),
                        outputs: outputs.clone(),
                        active_workspace: 0,
                        workspaces_count: 2,
                        workspace_keys: Vec::new(),
                        focused_window,
                    })
                }
                GnomeCommand::FocusWindow {
                    operation_id,
                    window_id,
                    ..
                } => {
                    let reply = match listed.iter_mut().find(|window| window.id == window_id) {
                        Some(window) => {
                            window.state.iconic = Some(false);
                            let unchanged = focused_window.replace(window_id) == Some(window_id);
                            OperationReply::AppliedState {
                                operation_id,
                                observed: Observation::Focus {
                                    window_id: focused_window,
                                },
                                unchanged,
                            }
                        }
                        None => OperationReply::Denied {
                            operation_id,
                            reason: "window-not-found".to_owned(),
                        },
                    };
                    GnomeResponse::OperationOutcome(reply)
                }
                GnomeCommand::MoveResizeWindow {
                    operation_id,
                    window_id,
                    frame,
                    ..
                } => match listed.iter_mut().find(|window| window.id == window_id) {
                    Some(window) => {
                        window.frame = frame;
                        GnomeResponse::OperationOutcome(OperationReply::Applied {
                            operation_id,
                            observed_frame: Some(frame),
                            signal_monotonic_us: None,
                        })
                    }
                    None => GnomeResponse::OperationOutcome(OperationReply::Denied {
                        operation_id,
                        reason: "no such window".to_owned(),
                    }),
                },
                other => panic!("unexpected {other:?}"),
            };
            drop(listed);
            write_frame(peer, &serde_json::to_vec(&response).unwrap()).unwrap();
        }
    });
    let driver: &'static GnomeSessionDriver = Box::leak(Box::new(GnomeSessionDriver::new(
        Arc::new(Mutex::new(client.with_kernel_ports(kernel_ports))),
    )));
    driver.snapshot().expect("the first snapshot");
    (driver, opened.recv().expect("the Shell's socket"))
}

fn output(connector: &str, x: i32) -> GnomeOutputDto {
    GnomeOutputDto {
        geometry: WireRect::new(x, 0, 1920, 1080),
        work_area: WireRect::new(x, 0, 1920, 1080),
        primary: x == 0,
        spans_workspaces: false,
        ..dto::output_dto(connector)
    }
}

fn one_window() -> Windows {
    Arc::new(Mutex::new(vec![managed(INITIAL_FRAME)]))
}

impl Opened {
    /// Pushes `event` (numbered after the ones before it) on the Shell's socket.
    fn push(&self, event: impl FnOnce(u64, u64) -> GnomeEvent) {
        let seq = self.seq.get() + 1;
        self.seq.set(seq);
        let event = event(seq, self.shell.epoch);
        write_frame(
            &mut &self.shell.socket,
            &serde_json::to_vec(&event).expect("an event"),
        )
        .expect("push an event");
    }
}

impl ConformanceHarness for GnomeHarness {
    fn slug(&self) -> BackendSlug {
        GNOME_WAYLAND_SLUG
    }

    fn profile(&self) -> SupportProfile {
        SupportProfile::Gnome
    }

    fn waivers(&self) -> Vec<Waiver> {
        Vec::new()
    }

    fn clock(&self) -> FakeClock {
        FakeClock::new()
    }

    fn timings(&self) -> BackendTimings {
        BackendTimings::DEFAULT
    }

    // The Shell lists one titled normal window of `test.app`.
    fn listing_facts(&self, _window: WindowId) -> ManageabilityFacts {
        ordinary_window_facts()
    }

    // The Shell lists the same connectors in the other order; it sends no transform.
    fn output_transition(&self) -> OutputTransition<'_> {
        let (before, _) = scripted_shell(
            vec![output("DP-1", 0), output("HDMI-1", 1920)],
            one_window(),
        );
        let (after, _) = scripted_shell(
            vec![output("HDMI-1", 1920), output("DP-1", 0)],
            one_window(),
        );
        let geometry = before.output_geometry().expect("output geometry");
        OutputTransition {
            before: before
                .output_enumeration()
                .expect("output enumeration")
                .outputs()
                .expect("outputs before"),
            after: after
                .output_enumeration()
                .expect("output enumeration")
                .outputs()
                .expect("outputs after"),
            geometry,
            output: OutputId::from_stable_key("DP-1"),
            native_rotation: None,
        }
    }

    fn listed_monitors(&self, connected: &[NativeMonitor]) -> Vec<(OutputInfo, OutputHandle)> {
        let outputs = (0..)
            .step_by(1920)
            .zip(connected)
            .map(|(x, monitor)| output(monitor.port, x))
            .collect();
        let ports = tempfile::tempdir().expect("a folder");
        write_kernel_ports(ports.path(), connected);
        listed_monitors(scripted_shell_on(outputs, one_window(), ports.path().into()).0)
    }

    // The Shell reports the work area under its 32-pixel top bar; Mutter lets a frame cover it.
    fn reserved_edge(&self) -> ReservedEdge<'_> {
        let (shell, _) = scripted_shell(
            vec![GnomeOutputDto {
                work_area: WireRect::new(0, 32, 1920, 1048),
                ..output("DP-1", 0)
            }],
            one_window(),
        );
        ReservedEdge {
            geometry: shell.output_geometry().expect("output geometry"),
            output: OutputId::from_stable_key("DP-1"),
            native_work_area: Rect::new(0, 32, 1920, 1048).expect("rect"),
            native_source: WorkAreaSource::TesseraComputedFromReservations,
        }
    }

    fn tombstone_session(&self, _clock: &FakeClock) -> TombstoneSession<'_> {
        let windows = one_window();
        let (session, _) = scripted_shell(vec![dto::output_dto("DP-1")], Arc::clone(&windows));
        TombstoneSession {
            session,
            window: WindowId::new(7),
            remove: Box::new(move || windows.lock().expect("the Shell's windows").clear()),
        }
    }

    fn open(&self, _scenario: Scenario) -> Result<OpenedSession<'_>, Unsupported> {
        let outputs = vec![output("DP-1", 0), output("HDMI-1", 1920)];
        let native = native_facts(&outputs);
        let windows: Windows = Arc::new(Mutex::new(
            ROLES
                .iter()
                .map(|&(role, id)| role_window(role, id))
                .collect(),
        ));
        let (driver, shell) = scripted_shell(outputs, Arc::clone(&windows));
        *self.opened.borrow_mut() = Some(Opened {
            driver,
            windows,
            shell,
            seq: Cell::new(0),
        });
        Ok(OpenedSession {
            subject: ContractSubject::from_driver(driver),
            fixture: ContractFixture {
                window: WindowId::new(7),
                gone_window: WindowId::new(99),
                unknown_workspace: tessera_core::WorkspaceId::new(99),
                unknown_output: OutputId::new(99),
                occupied_chord: chord("t", true, true),
                refused_window: None,
                pick_timeout: None,
                native,
            },
            // What the scripted Shell serves: the snapshot, the events and the frame placement.
            declared: CapabilityReport::from_operations(
                OperationSet::from_slice(&TILING_REQUIRED)
                    .with(BackendOperation::WindowFocusRequest),
            ),
            population: Population {
                outputs: vec![
                    OutputId::from_stable_key("DP-1"),
                    OutputId::from_stable_key("HDMI-1"),
                ],
                workspaces: vec![WorkspaceId::new(0), WorkspaceId::new(1)],
                windows: ROLES
                    .iter()
                    .map(|&(role, id)| (role, WindowId::new(id)))
                    .collect(),
            },
        })
    }

    // The extension reads every fact; it reports off-space as a constant false.

    fn inject(&self, fault: Fault) -> Injection {
        let opened = self.opened.borrow();
        let opened = opened.as_ref().expect("a session is open");
        match fault {
            Fault::EventFlood => {
                let windows = opened.windows.lock().expect("the Shell's windows").clone();
                for _ in 0..3 {
                    for window in &windows {
                        opened.push(|seq, epoch| GnomeEvent::WindowStateChanged {
                            seq,
                            epoch,
                            window_id: window.id,
                            state: window.state,
                        });
                    }
                }
            }
            Fault::WindowVanishesMidRequest => {
                opened
                    .windows
                    .lock()
                    .expect("the Shell's windows")
                    .retain(|window| window.id != 7);
                opened.push(|seq, epoch| GnomeEvent::WindowDisappeared {
                    seq,
                    epoch,
                    window_id: 7,
                });
            }
            Fault::PeerDrop => {
                opened
                    .shell
                    .socket
                    .shutdown(Shutdown::Both)
                    .expect("hang up the Shell");
            }
            Fault::RestartedSession => opened.push(|seq, epoch| GnomeEvent::SessionInvalidated {
                seq,
                epoch,
                reason: "shell_restarted".to_owned(),
            }),
            Fault::PermissionRevoked => {
                return Injection::Inapplicable {
                    reason: "GNOME Shell grants no session-wide permission to revoke: the \
                             extension is the integration",
                };
            }
        }
        // The Shell answers the snapshot after every event it pushed before it, so they are
        // all queued once it returns.
        let _ = opened.driver.snapshot();
        Injection::Performed
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        let opened = self.opened.borrow();
        opened.as_ref().expect("a session is open").driver.events()
    }
}

#[test]
fn the_gnome_backend_passes_the_backend_contract() {
    let found = run(&GnomeHarness::default());
    assert!(found.is_empty(), "{found:#?}");
}
