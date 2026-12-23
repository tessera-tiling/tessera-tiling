// SPDX-License-Identifier: GPL-3.0-or-later
//! The pointer is read in the logical space of the outputs.

use std::sync::Arc;

use tessera_backend::PointerPosition;
use tessera_backend::facets::OutputEnumeration;
use tessera_backend_test_support::FakeClock;
use tessera_backend_windows::WindowsUser32Session;
use tessera_core::geometry::Point;

use tessera_backend_windows::fake::FakeWin32Client;
use tessera_backend_windows::types::{MonitorInfoRecord, RawRect};

fn monitor(id: u64, name: &str, left: i32, dpi: u32, primary: bool) -> MonitorInfoRecord {
    let scaled = |pixels: i32| pixels * i32::try_from(dpi).unwrap() / 96;
    MonitorInfoRecord {
        identity: None,
        monitor_id: id,
        name: name.into(),
        friendly_name: None,
        monitor_rect: RawRect::new(left, 0, left + scaled(1920), scaled(1080)),
        work_area: RawRect::new(left, 0, left + scaled(1920), scaled(1040)),
        is_primary: primary,
        dpi_x: dpi,
        dpi_y: dpi,
        size_mm: None,
    }
}

fn session(client: &FakeWin32Client) -> WindowsUser32Session<FakeWin32Client> {
    client.insert_monitor(monitor(1, r"\\.\DISPLAY1", 0, 144, true));
    client.insert_monitor(monitor(2, r"\\.\DISPLAY2", 2880, 96, false));
    WindowsUser32Session::new(Arc::new(client.clone()), Arc::new(FakeClock::default()))
}

#[test]
fn the_pointer_is_inside_the_frame_of_one_output() {
    let client = FakeWin32Client::new();
    let session = session(&client);
    for physical in [
        Point::new(0, 0),
        Point::new(2879, 1619),
        Point::new(2880, 0),
        Point::new(4799, 1079),
    ] {
        client.set_cursor(physical);
        let pointer = session.pointer().unwrap();
        let outputs = session.outputs().unwrap();
        assert!(
            outputs.iter().any(|output| output
                .frame
                .is_some_and(|frame| frame.contains_point(pointer))),
            "{physical:?} became {pointer:?}, outside every output"
        );
    }
}

#[test]
fn a_pointer_on_the_second_output_is_in_its_logical_frame() {
    let client = FakeWin32Client::new();
    let session = session(&client);
    client.set_cursor(Point::new(2883, 10));
    assert_eq!(session.pointer().unwrap(), Point::new(1923, 10));
}

#[test]
fn a_pointer_on_no_monitor_is_an_error_not_a_made_up_point() {
    let client = FakeWin32Client::new();
    let session = session(&client);
    client.set_cursor(Point::new(-5, 10));
    assert!(session.pointer().is_err());
}
