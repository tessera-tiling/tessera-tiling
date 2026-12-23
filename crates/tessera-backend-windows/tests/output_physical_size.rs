// SPDX-License-Identifier: GPL-3.0-or-later
//! The physical size of each output is the monitor's size in millimetres, checked against its
//! logical frame and scale; a monitor without one is NotProvided, never a default.

use std::sync::Arc;

use tessera_backend::facets::OutputEnumeration;
use tessera_backend_test_support::contract::monitors::edid;
use tessera_backend_test_support::{FakeClock, assert_eq};
use tessera_backend_windows::WindowsUser32Session;
use tessera_backend_windows::fake::FakeWin32Client;
use tessera_backend_windows::types::{MonitorInfoRecord, RawRect};
use tessera_core::{PhysicalSize, PhysicalUnknown};

fn monitor(id: u64, left: i32, dpi: u32, size_mm: Option<(u32, u32)>) -> MonitorInfoRecord {
    let scaled = |pixels: i32| pixels * i32::try_from(dpi).unwrap() / 96;
    MonitorInfoRecord {
        edid: None,
        monitor_id: id,
        name: format!(r"\\.\DISPLAY{id}"),
        friendly_name: None,
        monitor_rect: RawRect::new(left, 0, left + scaled(1920), scaled(1080)),
        work_area: RawRect::new(left, 0, left + scaled(1920), scaled(1040)),
        is_primary: id == 1,
        dpi_x: dpi,
        dpi_y: dpi,
        size_mm,
    }
}

#[test]
fn each_output_carries_its_monitors_millimetres_checked_against_the_frame() {
    let client = Arc::new(FakeWin32Client::new());
    // A 27-inch panel at 96 dpi, a 15.6-inch laptop panel at 150 %, a monitor Windows reports
    // no size for, and a virtual display that reports zero.
    client.insert_monitor(monitor(1, 0, 96, Some((597, 336))));
    client.insert_monitor(monitor(2, 1920, 144, Some((344, 194))));
    client.insert_monitor(monitor(3, 4800, 96, None));
    client.insert_monitor(monitor(4, 6720, 96, Some((0, 0))));
    let session = WindowsUser32Session::new(client, Arc::new(FakeClock::default()));

    let sizes: Vec<_> = session
        .outputs()
        .expect("outputs")
        .into_iter()
        .map(|o| (o.name, o.physical_size))
        .collect();
    assert_eq!(
        sizes,
        vec![
            (
                "DISPLAY1".to_owned(),
                PhysicalSize::Reported {
                    width_mm: 597,
                    height_mm: 336
                }
            ),
            (
                "DISPLAY2".to_owned(),
                PhysicalSize::Reported {
                    width_mm: 344,
                    height_mm: 194
                }
            ),
            (
                "DISPLAY3".to_owned(),
                PhysicalSize::Unknown(PhysicalUnknown::NotProvided)
            ),
            (
                "DISPLAY4".to_owned(),
                PhysicalSize::Unknown(PhysicalUnknown::Implausible)
            ),
        ]
    );
}

#[test]
fn monitor_identity_and_physical_size_are_independent() {
    let client = Arc::new(FakeWin32Client::new());
    let mut panel = monitor(1, 0, 96, None);
    let bytes = edid("DEL", 0xa0b1, 0x0012_ab34);
    let identity = tessera_backend::parse_edid(&bytes).expect("the numbers of a monitor");
    panel.edid = Some(tessera_backend::Redacted(bytes));
    assert!(format!("{panel:?}").contains("edid: Some([redacted])"));
    client.insert_monitor(panel);
    client.insert_monitor(monitor(2, 1920, 96, Some((597, 336))));
    let session = WindowsUser32Session::new(client, Arc::new(FakeClock::default()));

    let outputs = session.outputs().expect("outputs");
    assert_eq!(outputs[0].identity.as_ref(), Some(&identity));
    assert_eq!(outputs[0].name, identity.label());
    assert_eq!(
        outputs[0].physical_size,
        PhysicalSize::Unknown(PhysicalUnknown::NotProvided)
    );
    assert!(outputs[1].identity.is_none());
    assert_eq!(
        outputs[1].physical_size,
        PhysicalSize::Reported {
            width_mm: 597,
            height_mm: 336
        }
    );
    assert!(format!("{outputs:?}").contains("Some(EdidIdentity([redacted]))"));
}
