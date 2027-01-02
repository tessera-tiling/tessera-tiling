// SPDX-License-Identifier: GPL-3.0-or-later
//! Inspection must classify the same maximized state as the session inventory.

use std::sync::Arc;

use tessera_backend::facets::{OutputEnumeration, OutputId};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_backend::{RawInspectionSource, SessionDriver};
use tessera_backend_test_support::FakeClock;
use tessera_backend_windows::fake::FakeWin32Client;
use tessera_backend_windows::session::WindowsUser32Session;
use tessera_backend_windows::types::{Hwnd, MonitorInfoRecord, RawRect, Win32WindowRecord};
use tessera_core::OutputId as CoreOutputId;
use tessera_core::rules::WindowRuleSet;

#[test]
fn inspection_keeps_maximized_windows_floating_until_restored() {
    let client = Arc::new(FakeWin32Client::new());
    client.insert_monitor(MonitorInfoRecord {
        edid: None,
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
    let session = WindowsUser32Session::new(client.clone(), Arc::new(FakeClock::default()));
    let hwnd = Hwnd::new(1);
    let rules = WindowRuleSet::default();

    for maximized in [true, false] {
        client.insert_window(Win32WindowRecord {
            hwnd,
            title: "Editor".into(),
            class_name: "EditorClass".into(),
            process_id: 1,
            is_visible: true,
            is_minimized: false,
            is_maximized: maximized,
            window_rect: RawRect::new(0, 0, 1200, 900),
            extended_frame_bounds: RawRect::new(0, 0, 1200, 900),
            desktop_id: tessera_core::observed::Observed::Known(None),
            monitor_id: 1,
        });
        let inventory = session.snapshot().expect("inventory");
        assert_eq!(inventory.windows.len(), 1);
        assert_eq!(
            inventory.windows[0].state.maximized,
            tessera_core::observed::Observed::Known(maximized)
        );
        assert_eq!(
            inventory.windows[0].state.fullscreen,
            tessera_core::observed::Observed::Known(false)
        );

        let inspected = session
            .inspection()
            .expect("inspection facet")
            .windows(
                InspectionRequest {
                    scope: InspectionScope::ManagedOnly,
                    titles: TitleVisibility::Visible,
                },
                &rules,
            )
            .expect("inspected windows");
        assert_eq!(inspected.len(), 1);
        assert_eq!(inspected[0].id, hwnd.raw());
        let expected = if maximized {
            tessera_core::rules::WindowPlacementClass::Maximized
        } else {
            tessera_core::rules::WindowPlacementClass::Tiled
        };
        assert_eq!(inspected[0].placement, expected);
    }
}

const DEVICE_KEY: &str = r"\\.\DISPLAY1";

fn monitor(monitor_id: u64) -> MonitorInfoRecord {
    MonitorInfoRecord {
        edid: None,
        monitor_id,
        name: DEVICE_KEY.into(),
        friendly_name: None,
        monitor_rect: RawRect::new(0, 0, 1920, 1080),
        work_area: RawRect::new(0, 0, 1920, 1040),
        is_primary: true,
        dpi_x: 96,
        dpi_y: 96,
        size_mm: None,
    }
}

fn window(is_visible: bool) -> Win32WindowRecord {
    let rect = RawRect::new(10, 20, 410, 320);
    Win32WindowRecord {
        hwnd: Hwnd::new(7),
        title: "App".into(),
        class_name: "AppClass".into(),
        process_id: 7000,
        is_visible,
        is_minimized: false,
        is_maximized: false,
        window_rect: rect,
        extended_frame_bounds: rect,
        desktop_id: tessera_core::observed::Observed::Known(None),
        monitor_id: 1,
    }
}

#[test]
fn listed_monitor_is_connected_and_has_its_frame() {
    let client = Arc::new(FakeWin32Client::new());
    client.insert_monitor(monitor(1));
    let session = WindowsUser32Session::new(client, Arc::new(FakeClock::default()));

    let outputs = session.outputs().expect("outputs");

    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0].output, OutputId::from_stable_key(DEVICE_KEY));
    assert!(outputs[0].connected);
    assert!(outputs[0].frame.is_some());
}

#[test]
fn inspection_preserves_fake_window_visibility() {
    let client = Arc::new(FakeWin32Client::new());
    client.insert_monitor(monitor(1));
    let session = WindowsUser32Session::new(client.clone(), Arc::new(FakeClock::default()));

    for visible in [false, true] {
        client.insert_window(window(visible));
        let listed = session.snapshot().expect("inventory").windows.len();
        assert_eq!(listed, usize::from(visible), "visible = {visible}");
    }
}
#[test]
fn a_previously_visible_window_stays_open_only_while_its_rectangle_is_readable() {
    let client = Arc::new(FakeWin32Client::new());
    client.insert_monitor(monitor(1));
    let hwnd = Hwnd::new(7);
    client.insert_window(window(true));
    let session = WindowsUser32Session::new(client.clone(), Arc::new(FakeClock::default()));

    assert_eq!(
        session.snapshot().expect("visible snapshot").windows.len(),
        1
    );
    client.windows.lock().unwrap().remove(&hwnd);
    client.unlisted.lock().unwrap().push(hwnd);
    let retained = session.snapshot().expect("readable stale frame");
    assert!(
        retained
            .elsewhere
            .known()
            .is_some_and(|windows| windows.contains(&hwnd.to_window_id()))
    );

    client.unlisted.lock().unwrap().clear();
    let gone = session.snapshot().expect("missing frame");
    assert!(
        gone.elsewhere
            .known()
            .is_some_and(|windows| !windows.contains(&hwnd.to_window_id()))
    );
}

#[test]
fn reassigned_monitor_handle_keeps_core_output_id() {
    // The core output id is 32 bits wide: the low half of the backend's stable identity.
    let expected = CoreOutputId::new(OutputId::from_stable_key(DEVICE_KEY).raw() as u32);

    // A new session per handle: the system hands the same device a new handle after a wake.
    for handle in [1, 2] {
        let client = Arc::new(FakeWin32Client::new());
        client.insert_monitor(monitor(handle));
        client.insert_window(Win32WindowRecord {
            monitor_id: handle,
            ..window(true)
        });
        let session = WindowsUser32Session::new(client, Arc::new(FakeClock::default()));
        let raw = session.raw_windows().expect("raw windows");
        assert_eq!(raw.len(), 1);
        assert_eq!(raw[0].snapshot.observed.output, expected, "handle {handle}");
    }
}
