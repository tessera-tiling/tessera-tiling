// SPDX-License-Identifier: GPL-3.0-or-later
//! The Windows backend passes the whole backend contract: the thin binding of the
//! conformance kit over `FakeWin32Client` (no live desktop).

use std::cell::RefCell;
use std::sync::Arc;

use tessera_backend::facets::{OutputEnumeration, WorkAreaSource};
use tessera_backend::registry::{BackendError, BackendEvent, BackendFactory};
use tessera_backend::timing::BackendTimings;
use tessera_backend::{
    BackendSlug, CapabilityReport, OutputHandle, OutputId, OutputInfo, SessionDriver,
    SupportProfile, WindowId, WindowSizeLimits, parse_edid,
};
use tessera_backend_test_support::FakeClock;
use tessera_backend_test_support::contract::conformance::{
    ConformanceHarness, Fault, Injection, OpenedSession, OutputTransition, Population,
    ReservedEdge, Role, Scenario, TombstoneSession, Unsupported, Waiver, ordinary_window_facts,
    run,
};
use tessera_backend_test_support::contract::monitors::{NativeMonitor, listed_monitors};
use tessera_backend_test_support::contract::{
    ContractFixture, ContractSubject, NativeFacts, chord,
};
use tessera_backend_windows::Win32Client;
use tessera_backend_windows::adapter::WINDOWS_SLUG;
use tessera_backend_windows::fake::FakeWin32Client;
use tessera_backend_windows::types::WinEvent;
use tessera_backend_windows::types::{
    DesktopGuid, Hwnd, MonitorInfoRecord, RawRect, Win32WindowRecord,
};
use tessera_backend_windows::{WindowsUser32Factory, WindowsUser32Session};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;

/// Whether the session's wake event is signaled right now (it auto-resets, so the probe
/// consumes the signal the rule is about to check). Off Windows the session has no
/// descriptor, so the caller polls and the wakeup rule passes.
fn with_wake_probe(subject: ContractSubject<'_>) -> ContractSubject<'_> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::WaitForSingleObject;

        subject.with_readiness(|wake| {
            // SAFETY: the descriptor borrows the session's live event handle.
            unsafe { WaitForSingleObject(HANDLE(wake.as_raw_handle()), 0) == WAIT_OBJECT_0 }
        })
    }
    #[cfg(not(windows))]
    subject
}

/// The session the harness opened last, which the faults are performed on and drained from.
#[derive(Default)]
struct WindowsHarness {
    opened: RefCell<
        Option<(
            Arc<FakeWin32Client>,
            &'static WindowsUser32Session<FakeWin32Client>,
        )>,
    >,
}

const MANAGED: u64 = 7;

/// The roles Windows can show: it lists no workspaces, so none needs one.
const ROLES: [(Role, u64); 5] = [
    (Role::Ordinary, 101),
    (Role::Minimized, 102),
    (Role::Fullscreen, 103),
    (Role::Maximized, 104),
    (Role::Transient, 105),
];

/// The window of the population that plays `role`, on the current desktop, not pinned; the
/// transient one is an ordinary record, since the adapter reads no modal flag.
fn role_window(role: Role, hwnd: u64) -> Win32WindowRecord {
    let mut window = Win32WindowRecord {
        desktop_id: tessera_core::observed::Observed::Known(Some(DesktopGuid::new([1; 16]))),
        ..app_window(hwnd)
    };
    match role {
        Role::Minimized => window.is_minimized = true,
        Role::Fullscreen => {
            window.window_rect = RawRect::new(0, 0, 1920, 1080);
            window.extended_frame_bounds = window.window_rect;
        }
        Role::Maximized => {
            window.is_maximized = true;
            window.window_rect = RawRect::new(1920, 0, 3840, 1080);
            window.extended_frame_bounds = window.window_rect;
            window.monitor_id = 2;
        }
        _ => {}
    }
    window
}

fn monitor(id: u64, name: &str, rect: RawRect, primary: bool) -> MonitorInfoRecord {
    MonitorInfoRecord {
        identity: None,
        monitor_id: id,
        name: name.into(),
        friendly_name: None,
        monitor_rect: rect,
        work_area: rect,
        is_primary: primary,
        dpi_x: 96,
        dpi_y: 96,
        size_mm: None,
    }
}

fn app_window(hwnd: u64) -> Win32WindowRecord {
    Win32WindowRecord {
        hwnd: Hwnd::new(hwnd),
        title: "App".into(),
        class_name: "AppClass".into(),
        process_id: 7000,
        is_visible: true,
        is_minimized: false,
        is_maximized: false,
        window_rect: RawRect::new(100, 100, 740, 580),
        extended_frame_bounds: RawRect::new(100, 100, 740, 580),
        desktop_id: tessera_core::observed::Observed::Known(None),
        monitor_id: 1,
    }
}

/// What User32 and DWM under the adapter hold: the fake's own answers to the native calls.
/// Windows declares no workspace list.
fn native_facts(client: &FakeWin32Client) -> NativeFacts {
    let hwnd = Hwnd::new(MANAGED);
    NativeFacts {
        frame: client
            .get_dwm_extended_frame_bounds(hwnd)
            .ok()
            .and_then(RawRect::to_rect),
        focused: client
            .get_foreground_window()
            .ok()
            .map(|foreground| foreground.map(Hwnd::to_window_id)),
        pointer: client.cursor_pos().ok(),
        size_limits: {
            let metadata = client.window_metadata(hwnd);
            Some(WindowSizeLimits {
                minimum: metadata.minimum_size,
                maximum: metadata.maximum_size,
            })
        },
        output_frames: client.enum_monitors().ok().map(|monitors| {
            monitors
                .iter()
                .filter_map(|monitor| monitor.monitor_rect.to_rect())
                .collect()
        }),
        workspaces: None,
        active_workspace: None,
    }
}

/// A session over `monitors`, living for the whole run.
fn session_with(
    monitors: Vec<MonitorInfoRecord>,
    clock: FakeClock,
) -> (
    Arc<FakeWin32Client>,
    &'static WindowsUser32Session<FakeWin32Client>,
) {
    let client = Arc::new(FakeWin32Client::new());
    for record in monitors {
        client.insert_monitor(record);
    }
    let session = Box::leak(Box::new(WindowsUser32Session::new(
        client.clone(),
        Arc::new(clock),
    )));
    (client, session)
}

impl ConformanceHarness for WindowsHarness {
    fn slug(&self) -> BackendSlug {
        WINDOWS_SLUG
    }

    fn profile(&self) -> SupportProfile {
        SupportProfile::Windows
    }

    fn waivers(&self) -> Vec<Waiver> {
        Vec::new()
    }

    fn inject(&self, fault: Fault) -> Injection {
        let opened = self.opened.borrow();
        let (client, _) = opened.as_ref().expect("a session is open");
        match fault {
            Fault::EventFlood => {
                for _ in 0..3 {
                    for (_, hwnd) in ROLES {
                        client.push_event(WinEvent::StateChanged(Hwnd::new(hwnd)));
                    }
                }
            }
            Fault::WindowVanishesMidRequest => {
                let hwnd = Hwnd::new(ROLES[0].1);
                client.windows.lock().unwrap().remove(&hwnd);
                client.push_event(WinEvent::Destroyed(hwnd));
            }
            Fault::RestartedSession => client.push_event(WinEvent::ShellRestarted),
            // User32 runs in process: there is no peer to lose, and lost hook events are an
            // event loss, not a dropped integration.
            Fault::PeerDrop => {
                return Injection::Inapplicable {
                    reason: "User32 runs in process, with no peer to drop",
                };
            }
            Fault::PermissionRevoked => {
                return Injection::Inapplicable {
                    reason: "Windows grants no session-wide permission to revoke: a UIPI refusal \
                             is per window",
                };
            }
        }
        Injection::Performed
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        let opened = self.opened.borrow();
        let (_, session) = opened.as_ref().expect("a session is open");
        session.events()
    }

    fn clock(&self) -> FakeClock {
        FakeClock::new()
    }

    fn timings(&self) -> BackendTimings {
        BackendTimings::DEFAULT
    }

    // The fixture lists one visible, titled, unowned application window.
    fn listing_facts(&self, _window: WindowId) -> tessera_core::rules::ManageabilityFacts {
        ordinary_window_facts()
    }

    // The same two displays on another boot: new monitor handles, the other enumeration order.
    // `EnumDisplayMonitors` carries no rotation.
    fn output_transition(&self) -> OutputTransition<'_> {
        let second = |id| monitor(id, "DISPLAY2", RawRect::new(1920, 0, 3840, 1080), false);
        let first = |id| monitor(id, "DISPLAY1", RawRect::new(0, 0, 1920, 1080), true);
        let (_, first_boot) = session_with(vec![first(1), second(2)], FakeClock::new());
        let (_, later_boot) = session_with(vec![second(9), first(7)], FakeClock::new());
        let before = first_boot.outputs().expect("first boot outputs");
        OutputTransition {
            output: before[0].output,
            before,
            after: later_boot.outputs().expect("later boot outputs"),
            geometry: first_boot,
            native_rotation: None,
        }
    }

    fn listed_monitors(&self, connected: &[NativeMonitor]) -> Vec<(OutputInfo, OutputHandle)> {
        let monitors = (0..)
            .zip(connected)
            .map(|(at, native)| MonitorInfoRecord {
                identity: native.edid.as_deref().and_then(parse_edid),
                ..monitor(
                    u64::from(at.cast_unsigned()) + 1,
                    &format!(r"\\.\DISPLAY{}", at + 1),
                    RawRect::new(at * 1920, 0, (at + 1) * 1920, 1080),
                    at == 0,
                )
            })
            .collect();
        listed_monitors(session_with(monitors, FakeClock::new()).1)
    }

    /// A monitor over a 40-pixel taskbar at its bottom edge; Windows lets a frame cover it.
    fn reserved_edge(&self) -> ReservedEdge<'_> {
        let (_, session) = session_with(
            vec![MonitorInfoRecord {
                identity: None,
                work_area: RawRect::new(0, 0, 1920, 1040),
                ..monitor(1, "DISPLAY1", RawRect::new(0, 0, 1920, 1080), true)
            }],
            FakeClock::new(),
        );
        ReservedEdge {
            output: session.outputs().expect("outputs")[0].output,
            geometry: session,
            native_work_area: Rect::new(0, 0, 1920, 1040).expect("rect"),
            native_source: WorkAreaSource::TesseraComputedFromReservations,
        }
    }

    fn tombstone_session(&self, clock: &FakeClock) -> TombstoneSession<'_> {
        let (client, session) = session_with(
            vec![monitor(1, "DISPLAY1", RawRect::new(0, 0, 1920, 1080), true)],
            clock.clone(),
        );
        let hwnd = Hwnd::new(MANAGED);
        client.insert_window(app_window(MANAGED));
        TombstoneSession {
            session,
            window: hwnd.to_window_id(),
            remove: Box::new(move || {
                client.windows.lock().unwrap().remove(&hwnd);
                client.push_event(WinEvent::Destroyed(hwnd));
            }),
        }
    }

    fn open(&self, _scenario: Scenario) -> Result<OpenedSession<'_>, Unsupported> {
        let client = Arc::new(FakeWin32Client::new());
        client.insert_monitor(MonitorInfoRecord {
            identity: None,
            monitor_id: 1,
            name: "DISPLAY1".into(),
            friendly_name: None,
            monitor_rect: RawRect::new(0, 0, 1920, 1080),
            work_area: RawRect::new(0, 0, 1920, 1040),
            is_primary: true,
            dpi_x: 96,
            dpi_y: 96,
            size_mm: None,
        });
        client.insert_monitor(monitor(
            2,
            "DISPLAY2",
            RawRect::new(1920, 0, 3840, 1080),
            false,
        ));
        for (role, hwnd) in ROLES {
            client.insert_window(role_window(role, hwnd));
        }
        // A borderless window over its whole monitor is fullscreen.
        client
            .styles
            .lock()
            .unwrap()
            .insert(Hwnd::new(ROLES[2].1), 0);
        // Another application holds Control+Alt+T (virtual key 0x54), the contract's occupied chord.
        client.hotkeys.lock().unwrap().insert(900, (0x0003, 0x54));
        client.insert_window(app_window(MANAGED));
        let clock = Arc::new(FakeClock::default());
        let declared = CapabilityReport::from_operations(
            WindowsUser32Factory::new(client.clone(), clock.clone())
                .probe()
                .operations(),
        );
        let native = native_facts(&client);
        // The session lives for the whole run: the harness owns it for the program's life.
        let session: &'static WindowsUser32Session<FakeWin32Client> =
            Box::leak(Box::new(WindowsUser32Session::new(client.clone(), clock)));
        let population = Population {
            outputs: session
                .outputs()
                .expect("outputs")
                .iter()
                .map(|output| output.output)
                .collect(),
            workspaces: Vec::new(),
            windows: ROLES
                .iter()
                .map(|(role, hwnd)| (*role, Hwnd::new(*hwnd).to_window_id()))
                .collect(),
        };
        *self.opened.borrow_mut() = Some((client, session));
        Ok(OpenedSession {
            subject: with_wake_probe(ContractSubject::from_driver(session)),
            fixture: ContractFixture {
                window: Hwnd::new(MANAGED).to_window_id(),
                gone_window: Hwnd::new(0xdead).to_window_id(),
                unknown_workspace: WorkspaceId::new(99),
                unknown_output: OutputId::new(99),
                occupied_chord: chord("t", true, true),
                refused_window: None,
                pick_timeout: None,
                native,
            },
            declared,
            population,
        })
    }
}

#[test]
fn the_windows_backend_passes_the_backend_contract() {
    let found = run(&WindowsHarness::default());
    assert!(found.is_empty(), "{found:#?}");
}
