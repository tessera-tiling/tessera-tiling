// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! The KWin backend passes the whole backend contract: the thin binding of the conformance
//! kit over the fake KWin script, on a private session bus the test starts for itself.

use crate::origin;

use crate::fake_script;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use fake_script::{Script, claim_bus, page, window};
use origin::AdmitOwnerOrigin;
use tessera_backend::BackendFactory;
use tessera_backend::facets::WorkAreaSource;
use tessera_backend::timing::BackendTimings;
use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, BackendSlug, CapabilityReport, OperationSet,
    OutputHandle, OutputId, OutputInfo, SessionDriver, SettlePolicy, SupportProfile,
    TILING_REQUIRED, WindowId,
};
use tessera_backend_bridge::{
    Observation, OperationReply, WindowStateDto, WireParent, WireParentId, WireRect, WireScale,
};
use tessera_backend_kwin::adapter::KWIN_WAYLAND_SLUG;
use tessera_backend_kwin::contracts::KwinSettlePolicy;
use tessera_backend_kwin::protocol::{
    BUS_NAME, INTERFACE, KWinCommand, KWinEvent, KWinOutputDto, KWinPush, KWinReply, KWinResponse,
    KWinWindowDto, OBJECT_PATH, PollRequest,
};
use tessera_backend_kwin::{KWinIpcClient, KWinWaylandAdapter, Timeouts};
use tessera_backend_test_support::FakeClock;
use tessera_backend_test_support::contract::conformance::{
    Check, ConformanceHarness, Fault, Injection, OpenedSession, OutputTransition, Population,
    ReservedEdge, Role, Scenario, TombstoneSession, Unsupported, Waiver, ordinary_window_facts,
    run,
};
use tessera_backend_test_support::contract::monitors::{
    NativeMonitor, listed_monitors, write_kernel_ports,
};
use tessera_backend_test_support::contract::{
    ContractFixture, ContractSubject, NativeFacts, chord,
};
use tessera_core::geometry::{Point, Rect};
use tessera_core::model::WorkspaceId;
use tessera_core::rules::ManageabilityFacts;

/// The operations the fake script announces.
const ANNOUNCED: &[&str] = &[
    "request_snapshot_page",
    "move_resize_window",
    "focus_window",
];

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

/// One poll of the script's loop; `None` when the bus call timed out.
fn poll(script: &Script, epoch: u64) -> Option<KWinReply> {
    let frame = fake_script::json(&PollRequest { epoch });
    let reply = futures_lite::future::block_on(script.0.call_method(
        Some(BUS_NAME),
        OBJECT_PATH,
        Some(INTERFACE),
        "Poll",
        &frame,
    ))
    .ok()?;
    let body: String = reply.body().deserialize().expect("a reply is one string");
    Some(serde_json::from_str(&body).expect("a reply is a frame"))
}

/// What the fake script lists: the outputs in its own numbering and the windows, under the
/// epoch of its last `Hello`, numbering the events it pushes.
struct ScriptState {
    script: Script,
    outputs: Mutex<Vec<KWinOutputDto>>,
    windows: Mutex<Vec<KWinWindowDto>>,
    epoch: AtomicU64,
    seq: AtomicU64,
}

impl ScriptState {
    /// What the script holds: window 7's frame while it is listed, the outputs, the focus on the first window it
    /// lists, and the pointer every page it sends carries. It serves no size limits or workspace
    /// list.
    fn native(&self) -> NativeFacts {
        let sent = page(0, 0, 1, Vec::new());
        let windows = self.windows.lock().unwrap();
        NativeFacts {
            frame: windows
                .iter()
                .find(|window| window.id == 7)
                .and_then(|window| window.frame)
                .and_then(WireRect::to_rect),
            focused: Some(windows.first().map(|window| WindowId::new(window.id))),
            pointer: sent.pointer.map(|point| Point::new(point.x, point.y)),
            size_limits: None,
            output_frames: Some(
                self.outputs
                    .lock()
                    .unwrap()
                    .iter()
                    .filter_map(|output| output.geometry.and_then(WireRect::to_rect))
                    .collect(),
            ),
            workspaces: None,
            active_workspace: None,
        }
    }

    /// Says `Hello` again, as a restarted script does, and serves the new epoch's polls.
    fn hello(&'static self) {
        let epoch = self.script.hello_announcing(ANNOUNCED);
        self.epoch.store(epoch, Ordering::Release);
        self.seq.store(0, Ordering::Release);
        thread::spawn(move || self.serve(epoch));
    }

    /// Answers the polls of `epoch` until a later `Hello` replaces it.
    fn serve(&self, epoch: u64) {
        let mut focused = 7;
        loop {
            // An idle long poll can outlive the call timeout between two cases: ask again.
            let reply = poll(&self.script, epoch);
            if self.epoch.load(Ordering::Acquire) != epoch {
                return;
            }
            let response = match reply {
                Some(KWinReply::Command(KWinCommand::RequestSnapshotPage { .. })) => {
                    let mut listed = page(epoch, 0, 1, self.windows.lock().unwrap().clone());
                    listed.outputs = self.outputs.lock().unwrap().clone();
                    listed.active_workspace = 1;
                    listed.workspaces_count = 2;
                    listed.focused_window = listed
                        .windows
                        .iter()
                        .any(|window| window.id == focused)
                        .then_some(focused);
                    KWinResponse::SnapshotPage(listed)
                }
                Some(KWinReply::Command(KWinCommand::FocusWindow {
                    operation_id,
                    window_id,
                    ..
                })) => {
                    let mut windows = self.windows.lock().unwrap();
                    let reply = match windows.iter_mut().find(|window| window.id == window_id) {
                        Some(window) => {
                            window.state.iconic = Some(false);
                            let unchanged = focused == window_id;
                            focused = window_id;
                            OperationReply::AppliedState {
                                operation_id,
                                observed: Observation::Focus {
                                    window_id: Some(focused),
                                },
                                unchanged,
                            }
                        }
                        None => OperationReply::Denied {
                            operation_id,
                            reason: "window-not-found".to_owned(),
                        },
                    };
                    KWinResponse::OperationOutcome(reply)
                }
                Some(KWinReply::Command(KWinCommand::MoveResizeWindow {
                    operation_id,
                    window_id,
                    frame,
                    ..
                })) => {
                    let mut windows = self.windows.lock().unwrap();
                    match windows.iter_mut().find(|window| window.id == window_id) {
                        Some(window) => {
                            window.frame = Some(frame);
                            KWinResponse::OperationOutcome(OperationReply::Applied {
                                operation_id,
                                observed_frame: Some(frame),
                                signal_monotonic_us: None,
                            })
                        }
                        None => KWinResponse::OperationOutcome(OperationReply::Denied {
                            operation_id,
                            reason: "no such window".to_owned(),
                        }),
                    }
                }
                None | Some(KWinReply::Idle) => continue,
                Some(other) => panic!("poll answered {other:?}"),
            };
            let taken = self.script.push(&KWinPush::Response { epoch, response });
            assert_eq!(taken, KWinReply::Accepted);
        }
    }

    /// Pushes the event `event` builds from the next sequence number and the current epoch.
    fn push(&self, event: impl FnOnce(u64, u64) -> KWinEvent) {
        let seq = self.seq.fetch_add(1, Ordering::AcqRel) + 1;
        let event = event(seq, self.epoch.load(Ordering::Acquire));
        assert_eq!(
            self.script.push(&KWinPush::Event(event)),
            KWinReply::Accepted
        );
    }
}

/// The window of `role` as the script lists it: every fact read, off-space always false.
fn role_window(role: Role, id: u64) -> KWinWindowDto {
    let (frame, output) = match role {
        Role::Ordinary => (WireRect::new(10, 20, 640, 480), 1),
        Role::Fullscreen => (WireRect::new(0, 0, 1920, 1080), 1),
        Role::Maximized => (WireRect::new(1920, 0, 1920, 1080), 2),
        _ => (WireRect::new(200, 200, 400, 300), 1),
    };
    KWinWindowDto {
        frame: Some(frame),
        output: Some(output),
        workspaces: match role {
            Role::OtherWorkspace => vec![2],
            Role::Sticky => Vec::new(),
            _ => vec![1],
        },
        state: WindowStateDto {
            iconic: Some(role == Role::Minimized),
            fullscreen: Some(role == Role::Fullscreen),
            modal: Some(role == Role::Transient),
            sticky: Some(role == Role::Sticky),
            fixed_size: Some(false),
            maximized: Some(role == Role::Maximized),
        },
        parent: if role == Role::Transient {
            WireParent::Id(WireParentId::try_from(7).expect("a parent id"))
        } else {
            WireParent::None
        },
        ..window(id)
    }
}

fn population_windows() -> Vec<KWinWindowDto> {
    ROLES
        .iter()
        .map(|&(role, id)| role_window(role, id))
        .collect()
}

fn two_outputs() -> Vec<KWinOutputDto> {
    vec![output(1, "DP-1", 0), output(2, "HDMI-1", 1920)]
}

fn output(id: u64, name: &str, x: i32) -> KWinOutputDto {
    KWinOutputDto {
        id,
        name: name.to_owned(),
        geometry: Some(WireRect::new(x, 0, 1920, 1080)),
        work_area: Some(WireRect::new(x, 0, 1920, 1080)),
        scale: Some(WireScale(1.0)),
        primary: id == 1,
    }
}

/// The adapter claims the well-known bus name, so one session serves every input of the run.
#[derive(Default)]
struct KwinHarness {
    session: OnceLock<(&'static dyn SessionDriver, &'static ScriptState)>,
    client: OnceLock<Arc<KWinIpcClient>>,
    /// The client's clock, which judges the script's silence.
    script_clock: FakeClock,
    /// What the kernel lists on the computer of the script.
    kernel_ports: OnceLock<tempfile::TempDir>,
}

impl KwinHarness {
    fn kernel_ports(&self) -> &std::path::Path {
        self.kernel_ports
            .get_or_init(|| tempfile::tempdir().expect("a folder"))
            .path()
    }

    fn session(&self) -> (&'static dyn SessionDriver, &'static ScriptState) {
        *self.session.get_or_init(|| {
            let client = KWinIpcClient::with_origin_and_clock(
                Timeouts::default(),
                Arc::new(AdmitOwnerOrigin),
                Arc::new(self.script_clock.clone()),
            );
            let client = Arc::new(client.with_kernel_ports(self.kernel_ports().into()));
            let _ = self.client.set(Arc::clone(&client));
            let adapter: &'static KWinWaylandAdapter =
                Box::leak(Box::new(KWinWaylandAdapter::with_client(client)));
            Box::leak(Box::new(claim_bus(|builder| adapter.serve(builder))));
            let state: &'static ScriptState = Box::leak(Box::new(ScriptState {
                script: crate::fake_script::connect_script(),
                outputs: Mutex::new(two_outputs()),
                windows: Mutex::new(population_windows()),
                epoch: AtomicU64::new(0),
                seq: AtomicU64::new(0),
            }));
            state.hello();
            let driver: &'static dyn SessionDriver =
                Box::leak(adapter.open_inspection().expect("inspection driver"));
            driver.snapshot().expect("the first snapshot");
            (driver, state)
        })
    }

    /// The outputs the adapter lists once the script lists `outputs`.
    fn outputs_after(&self, outputs: Vec<KWinOutputDto>) -> Vec<OutputInfo> {
        let (driver, state) = self.session();
        *state.outputs.lock().unwrap() = outputs;
        let _ = driver.events();
        driver.snapshot().expect("snapshot").outputs
    }
}

impl ConformanceHarness for KwinHarness {
    fn slug(&self) -> BackendSlug {
        KWIN_WAYLAND_SLUG
    }

    fn profile(&self) -> SupportProfile {
        SupportProfile::KdePlasma
    }

    // Recorded from the checks this harness failed before the kit applied them all; the run
    // fails once one of them passes.
    fn waivers(&self) -> Vec<Waiver> {
        vec![Waiver {
            check: Check::DerivedCapabilities,
            since: "2026-12-12",
            reason: "the fake script declares the tiling set while the session offers inspect, \
                         pointer, size limits and workspace facets",
        }]
    }

    fn clock(&self) -> FakeClock {
        self.script_clock.clone()
    }

    fn timings(&self) -> BackendTimings {
        KwinSettlePolicy.timings()
    }

    // The script lists one titled normal window of `org.example.app`.
    fn listing_facts(&self, _window: WindowId) -> ManageabilityFacts {
        ordinary_window_facts()
    }

    // The script numbers outputs by position: a monitor leaving renumbers the others. It sends no
    // transform.
    fn output_transition(&self) -> OutputTransition<'_> {
        let before = self.outputs_after(vec![output(1, "DP-1", 0), output(2, "HDMI-1", 1920)]);
        let after = self.outputs_after(vec![output(1, "HDMI-1", 1920), output(2, "DP-1", 0)]);
        let (driver, _) = self.session();
        OutputTransition {
            output: after[1].output,
            before,
            after,
            geometry: driver.output_geometry().expect("output geometry"),
            native_rotation: None,
        }
    }

    fn listed_monitors(&self, connected: &[NativeMonitor]) -> Vec<(OutputInfo, OutputHandle)> {
        let outputs = (1..)
            .zip((0..).step_by(1920))
            .zip(connected)
            .map(|((id, x), monitor)| output(id, monitor.port, x))
            .collect();
        write_kernel_ports(self.kernel_ports(), connected);
        self.outputs_after(outputs);
        listed_monitors(self.session().0)
    }

    // The script reports the work area under a 44-pixel bottom panel; KWin lets a frame cover it.
    fn reserved_edge(&self) -> ReservedEdge<'_> {
        let outputs = self.outputs_after(vec![
            KWinOutputDto {
                work_area: Some(WireRect::new(0, 0, 1920, 1036)),
                ..output(1, "DP-1", 0)
            },
            output(2, "HDMI-1", 1920),
        ]);
        let (driver, _) = self.session();
        ReservedEdge {
            geometry: driver.output_geometry().expect("output geometry"),
            output: outputs[0].output,
            native_work_area: Rect::new(0, 0, 1920, 1036).expect("rect"),
            native_source: WorkAreaSource::TesseraComputedFromReservations,
        }
    }

    fn tombstone_session(&self, _clock: &FakeClock) -> TombstoneSession<'_> {
        let (session, state) = self.session();
        TombstoneSession {
            session,
            window: WindowId::new(7),
            remove: Box::new(move || {
                state
                    .windows
                    .lock()
                    .unwrap()
                    .retain(|window| window.id != 7);
            }),
        }
    }

    // Every scenario starts from the whole fixture; a fault scenario from a fresh `Hello`, its
    // announcement drained, so the fault's events are the only ones after it.
    fn open(&self, scenario: Scenario) -> Result<OpenedSession<'_>, Unsupported> {
        let (driver, state) = self.session();
        *state.windows.lock().unwrap() = population_windows();
        if scenario != Scenario::Steady {
            // The script of a dropped peer is silent until this Hello.
            state.hello();
        }
        let outputs = self.outputs_after(two_outputs());
        if scenario != Scenario::Steady {
            let _ = driver.tick();
            let _ = driver.events();
            driver.snapshot().expect("the snapshot after the Hello");
            let _ = driver.events();
        }
        Ok(OpenedSession {
            subject: ContractSubject::from_driver(driver).with_timeline(&self.script_clock),
            fixture: ContractFixture {
                window: WindowId::new(7),
                gone_window: WindowId::new(99),
                unknown_workspace: WorkspaceId::new(99),
                unknown_output: OutputId::new(99),
                occupied_chord: chord("t", true, true),
                refused_window: None,
                pick_timeout: None,
                native: state.native(),
            },
            // What the fake script serves: the snapshot, the events and the frame placement.
            declared: CapabilityReport::from_operations(
                OperationSet::from_slice(&TILING_REQUIRED)
                    .with(BackendOperation::WindowFocusRequest),
            ),
            population: Population {
                outputs: outputs.iter().map(|output| output.output).collect(),
                workspaces: vec![WorkspaceId::new(0), WorkspaceId::new(1)],
                windows: ROLES
                    .iter()
                    .map(|&(role, id)| (role, WindowId::new(id)))
                    .collect(),
            },
        })
    }

    // The script reads every fact; it reports off-space as a constant false.

    fn inject(&self, fault: Fault) -> Injection {
        let (_, state) = self.session();
        match fault {
            Fault::EventFlood => {
                let windows = state.windows.lock().unwrap().clone();
                for _ in 0..3 {
                    for listed in &windows {
                        state.push(|seq, epoch| KWinEvent::WindowStateChanged {
                            seq,
                            epoch,
                            window_id: listed.id,
                            window_type: listed.window_type,
                            state: listed.state,
                        });
                    }
                }
            }
            Fault::WindowVanishesMidRequest => {
                state
                    .windows
                    .lock()
                    .unwrap()
                    .retain(|window| window.id != 7);
                state.push(|seq, epoch| KWinEvent::WindowDisappeared {
                    seq,
                    epoch,
                    window_id: 7,
                    window_type: tessera_backend_bridge::WireWindowType::Normal,
                });
            }
            Fault::RestartedSession => state.hello(),
            // The script stops polling and stays silent past the liveness window; a call it was
            // already making can refresh the session, so the window is passed until it lapses.
            Fault::PeerDrop => {
                state.epoch.store(u64::MAX, Ordering::Release);
                let client = self.client.get().expect("the session's client");
                while client.is_connected() {
                    self.script_clock
                        .advance(Timeouts::default().liveness + Duration::from_secs(1));
                }
            }
            Fault::PermissionRevoked => {
                return Injection::Inapplicable {
                    reason: "KWin grants no session-wide permission to revoke: the script is the \
                             integration",
                };
            }
        }
        Injection::Performed
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.session().0.events()
    }
}

#[test]
fn the_kwin_backend_passes_the_backend_contract() {
    crate::test_env::private_session_bus(env!("CARGO_CRATE_NAME"));
    let found = run(&KwinHarness::default());
    assert!(found.is_empty(), "{found:#?}");
}

/// `callDBus` tells the script nothing about a call that failed, so a script whose `Poll` is open
/// at the quit, or comes during it, gets its refusal before the connection closes.
#[test]
fn a_quit_refuses_the_open_poll_before_it_leaves_the_bus() {
    crate::test_env::private_session_bus(env!("CARGO_CRATE_NAME"));
    let adapter = KWinWaylandAdapter::with_client(Arc::new(KWinIpcClient::with_origin(
        Timeouts::default(),
        Arc::new(AdmitOwnerOrigin),
    )));
    let service = adapter
        .serve(zbus::connection::Builder::session())
        .expect("the name is free on a private bus");
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let open = std::thread::spawn(move || poll(&script, epoch));
    adapter.leave(service);
    let answer = open.join().expect("the script thread ends");
    assert!(
        matches!(answer, Some(KWinReply::Refused { .. })),
        "{answer:?}"
    );
}
