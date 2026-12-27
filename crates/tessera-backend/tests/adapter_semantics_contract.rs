// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared adapter-semantics checkers reject the divergent behaviours they
//! were written for and pass the conforming ones (B15: window state, inspection,
//! rotation and `OutputId` meaning is the same for every adapter).

use tessera_backend::facets::{
    FrameExtents, GeometryOutcome, GeometryStatus, MaximumClientSize, MinimumClientSize,
    OutputGeometry, OutputId, OutputInfo, WindowInfo, WindowState, WorkAreaSource,
    fit_frame_request,
};
use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, DiagnosticCode, EdidIdentity, OperationResult,
    OutputHandle, ScreenSpace, SessionDriver, Snapshot, UnsupportedReason, WindowId,
    WindowSizeLimits, unsupported_operation,
};
use tessera_backend_test_support::contract::monitors::{NativeMonitor, monitor_key_violations};
use tessera_backend_test_support::contract::{
    no_display_violations, output_identity_violations, unreadable_frame_violations,
    unreported_rotation_violations, window_state_violations,
};
use tessera_core::WorkspaceId;
use tessera_core::geometry::{RationalScale, Rect, Rotation};
use tessera_core::observed::Observed;

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rect {
    Rect::new(x, y, w, h).expect("non-empty rectangle")
}

const WINDOW: u64 = 7;

fn window(fullscreen: bool, frame: Rect) -> WindowInfo {
    WindowInfo {
        window: WindowId::new(WINDOW),
        frame,
        client: frame,
        extents: Some(FrameExtents::new(0, 0, 0, 0)),
        state: WindowState {
            fullscreen: Observed::Known(fullscreen),
            ..tessera_backend_test_support::ordinary()
        },
        membership: WorkspaceId::new(0).into(),
        output: None,
    }
}

fn snapshot(windows: Vec<WindowInfo>) -> Snapshot {
    Snapshot {
        screen: rect(0, 0, 1920, 1080),
        active_window: None,
        windows,
        workspace: WorkspaceId::new(0),
        workspaces: vec![WorkspaceId::new(0)],
        elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
        workspace_names: vec![String::new()],
        workspace_keys: Vec::new(),
        outputs: Vec::new(),
    }
}

/// A driver that answers one fixed snapshot and one fixed event batch.
struct Fixed {
    snapshot: Result<Snapshot, ()>,
    events: Vec<BackendEvent>,
}

impl SessionDriver for Fixed {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        self.snapshot
            .clone()
            .map_err(|()| BackendError::malformed("screen", "no display"))
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(self.events.clone())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> ScreenSpace {
        ScreenSpace::Root
    }
}

fn state_event(fullscreen: bool) -> BackendEvent {
    BackendEvent::WindowStateChanged {
        window: WindowId::new(WINDOW),
        state: WindowState {
            fullscreen: Observed::Known(fullscreen),
            ..tessera_backend_test_support::ordinary()
        },
    }
}

#[test]
fn a_maximized_window_reported_fullscreen_is_a_violation() {
    let old = Fixed {
        snapshot: Ok(snapshot(vec![window(true, rect(0, 0, 800, 600))])),
        events: vec![state_event(true)],
    };
    let found = window_state_violations(&old, WindowId::new(WINDOW));
    assert!(found.iter().any(|v| v.contains("snapshot")), "{found:?}");
    assert!(found.iter().any(|v| v.contains("event")), "{found:?}");

    let conforming = Fixed {
        snapshot: Ok(snapshot(vec![window(false, rect(0, 0, 800, 600))])),
        events: vec![state_event(false)],
    };
    assert!(window_state_violations(&conforming, WindowId::new(WINDOW)).is_empty());
}

#[test]
fn a_placeholder_frame_for_an_unreadable_window_is_a_violation() {
    let old = Fixed {
        snapshot: Ok(snapshot(vec![window(false, rect(0, 0, 1, 1))])),
        events: Vec::new(),
    };
    let found = unreadable_frame_violations(&old, None, WindowId::new(WINDOW));
    assert_eq!(found, ["frame.fabricated-in-snapshot: 1x1"]);

    let conforming = Fixed {
        snapshot: Ok(snapshot(Vec::new())),
        events: Vec::new(),
    };
    assert!(unreadable_frame_violations(&conforming, None, WindowId::new(WINDOW)).is_empty());
}

#[test]
fn a_stand_in_screen_without_a_display_is_a_violation() {
    let old = Fixed {
        snapshot: Ok(snapshot(Vec::new())),
        events: Vec::new(),
    };
    let found = no_display_violations(&old, None);
    assert_eq!(
        found,
        ["screen.fabricated-without-display: 1920x1080, 0 outputs"]
    );

    let conforming = Fixed {
        snapshot: Err(()),
        events: Vec::new(),
    };
    assert!(no_display_violations(&conforming, None).is_empty());
}

struct Geometry {
    rotation: Result<Rotation, BackendError>,
}

impl OutputGeometry for Geometry {
    fn work_area_source(&self) -> WorkAreaSource {
        WorkAreaSource::TesseraComputedFromReservations
    }
    fn work_area(&self, _output: OutputId) -> Result<Rect, BackendError> {
        Ok(rect(0, 0, 1920, 1080))
    }

    fn scale(&self, _output: OutputId) -> Result<RationalScale, BackendError> {
        Ok(RationalScale::ONE)
    }

    fn rotation(&self, _output: OutputId) -> Result<Rotation, BackendError> {
        self.rotation.clone()
    }
}

#[test]
fn an_invented_normal_rotation_is_a_violation() {
    let output = OutputId::from_stable_key("DP-1");
    let old = Geometry {
        rotation: Ok(Rotation::Normal),
    };
    let found = unreported_rotation_violations(&old, output);
    assert_eq!(
        found,
        [
            "rotation.invented: Normal",
            "rotation.invented-in-space: Normal"
        ]
    );

    let conforming = Geometry {
        rotation: Err(unsupported_operation(
            BackendOperation::OutputGeometryRead,
            UnsupportedReason::NotImplemented,
        )),
    };
    assert!(unreported_rotation_violations(&conforming, output).is_empty());
}

fn listed(name: &str, id: OutputId) -> OutputInfo {
    OutputInfo {
        identity: None,
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        output: id,
        name: name.to_owned(),
        frame: Some(rect(0, 0, 1920, 1080)),
        primary: false,
        connected: true,
        connector: None,
    }
}

#[test]
fn an_output_id_that_follows_the_listing_order_is_a_violation() {
    // The positional index of the old implementation: swapping pages swaps the ids.
    let before = [
        listed("DP-1", OutputId::new(1)),
        listed("HDMI-1", OutputId::new(2)),
    ];
    let after = [
        listed("HDMI-1", OutputId::new(1)),
        listed("DP-1", OutputId::new(2)),
    ];
    let found = output_identity_violations(&before, &after);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].starts_with("outputs.identity-shifts-with-order: DP-1"));

    let stable = |name: &str| OutputId::from_stable_key(name);
    let before = [
        listed("DP-1", stable("DP-1")),
        listed("HDMI-1", stable("HDMI-1")),
    ];
    let after = [
        listed("HDMI-1", stable("HDMI-1")),
        listed("DP-1", stable("DP-1")),
    ];
    assert!(output_identity_violations(&before, &after).is_empty());
}

/// An adapter that reads no EDID, one that reports a serial number of its own and one that lists
/// one monitor less are each named with their case.
#[test]
fn an_adapter_that_names_a_monitor_in_its_own_way_is_a_violation() {
    let listed = |connected: &[NativeMonitor], serial: Option<u32>| {
        connected
            .iter()
            .map(|monitor| {
                let mut output = listed(monitor.port, OutputId::from_stable_key(monitor.port));
                let [maker, product, _] = monitor.numbers;
                output.identity =
                    serial.and_then(|own| EdidIdentity::from_numbers(maker, product, own));
                let handle = OutputHandle::of(&output);
                (output, handle)
            })
            .collect::<Vec<_>>()
    };
    let honest = |connected: &[NativeMonitor]| {
        connected
            .iter()
            .flat_map(|monitor| listed(std::slice::from_ref(monitor), Some(monitor.numbers[2])))
            .collect::<Vec<_>>()
    };
    assert_eq!(monitor_key_violations(honest), Vec::<String>::new());

    let blind = monitor_key_violations(|connected| listed(connected, None));
    assert_eq!(
        blind[0],
        "outputs.monitor-key: serial number: del-a0b1-0012ab34 expected, port-dp-1 given"
    );
    let own = monitor_key_violations(|connected| listed(connected, Some(5)));
    assert!(own[0].ends_with("del-a0b1-00000005 given"), "{own:?}");
    let lost = monitor_key_violations(|connected| listed(&connected[1..], None));
    assert_eq!(
        lost[0],
        "outputs.monitor-lost: serial number: 1 connected, 0 listed"
    );
}

#[test]
fn a_frame_request_is_refused_or_fitted_by_the_windows_own_limits() {
    let held = rect(0, 0, 400, 300);
    let mut decorated = window(false, held);
    decorated.client = rect(5, 25, 390, 270);
    let limits = WindowSizeLimits {
        minimum: Some(MinimumClientSize {
            width: 300,
            height: 200,
        }),
        maximum: Some(MaximumClientSize {
            width: 500,
            height: 0,
        }),
    };
    let fit = |target, window| fit_frame_request(target, window, limits);

    // The limits are of the client area; a maximum of 0 limits nothing on its axis.
    assert_eq!(
        fit(rect(1, 2, 100, 2000), Some(&decorated)),
        Ok(rect(1, 2, 310, 2000))
    );
    assert_eq!(
        fit(rect(1, 2, 900, 100), Some(&decorated)),
        Ok(rect(1, 2, 510, 230))
    );
    assert_eq!(fit(rect(1, 2, 100, 100), None), Ok(rect(1, 2, 100, 100)));

    let mut fixed = decorated.clone();
    fixed.state.fixed_size = Observed::Known(true);
    let moved = rect(10, 10, 400, 300);
    assert_eq!(fit(moved, Some(&fixed)), Ok(moved));
    assert_eq!(
        fit(rect(0, 0, 400, 301), Some(&fixed)),
        Err(DiagnosticCode::WindowFixed)
    );
    assert_eq!(
        fit(held, Some(&window(true, held))),
        Err(DiagnosticCode::WindowFullscreen)
    );

    let above = WindowSizeLimits {
        minimum: Some(MinimumClientSize {
            width: 700,
            height: 0,
        }),
        ..limits
    };
    assert_eq!(
        fit_frame_request(rect(0, 0, 640, 480), Some(&window(false, held)), above),
        Ok(rect(0, 0, 500, 480))
    );
}
#[test]
fn a_maximum_of_16384_or_more_on_an_axis_limits_nothing() {
    let held = rect(0, 0, 400, 300);
    let decorated = window(false, held);
    let limits = WindowSizeLimits {
        minimum: None,
        maximum: Some(MaximumClientSize {
            width: 16384,
            height: 16383,
        }),
    };
    let fit = |target, window| fit_frame_request(target, window, limits);

    assert_eq!(
        fit(rect(0, 0, 20000, 100), Some(&decorated)),
        Ok(rect(0, 0, 20000, 100))
    );
    assert_eq!(
        fit(rect(0, 0, 100, 20000), Some(&decorated)),
        Ok(rect(0, 0, 100, 16383))
    );
}
#[test]
fn reaching_a_pre_clamped_target_is_a_partial_clamp() {
    use tessera_backend_test_support::FakeClock;
    let requested = rect(0, 0, 20000, 100);
    let clamped = rect(0, 0, 16384, 100);
    let observed = GeometryOutcome::new(
        WindowId::new(WINDOW),
        clamped,
        clamped,
        GeometryStatus::Applied,
    );
    let result = OperationResult::applied(observed, &FakeClock::new());

    let judgment = GeometryOutcome::against_request(result, requested);
    assert!(matches!(
        judgment,
        OperationResult::Partial {
            detail: DiagnosticCode::IncompleteObservation,
            ..
        }
    ));
    if let OperationResult::Partial {
        observed: Some(out),
        ..
    } = judgment
    {
        assert_eq!(out.status, GeometryStatus::Clamped);
        assert_eq!(out.requested, requested);
    } else {
        panic!("Expected Partial, got {:?}", judgment);
    }
}
