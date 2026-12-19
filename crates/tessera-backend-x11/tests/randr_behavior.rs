// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

use tessera_backend::OutputId;
use tessera_backend_test_support::assert_eq;
use tessera_backend_x11::xfwm4::randr::{
    MonitorGeometry, MonitorReads, ObservedMonitor, OutputCache, OutputIdentity, builtin_output,
    identity_for_output, monitor_for_output, observe_monitor, observe_monitors, order_monitors,
};
use tessera_core::geometry::{Rect, Rotation};
use tessera_core::model::topology::BUILTIN_CONNECTOR_PREFIXES;
use tessera_core::{OutputKey, PhysicalSize, PhysicalUnknown};

fn edid(manufacturer: &str, product: u16, serial: u32) -> Vec<u8> {
    let mut result = vec![0; 128];
    result[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]);
    let bytes = manufacturer.as_bytes();
    let code = (u16::from(bytes[0] - b'A' + 1) << 10)
        | (u16::from(bytes[1] - b'A' + 1) << 5)
        | u16::from(bytes[2] - b'A' + 1);
    result[8..10].copy_from_slice(&code.to_be_bytes());
    result[10..12].copy_from_slice(&product.to_le_bytes());
    result[12..16].copy_from_slice(&serial.to_le_bytes());
    result
}

/// A monitor on `connector`, with the identity the connector alone produces.
fn connector_monitor(connector: &str) -> ObservedMonitor {
    ObservedMonitor {
        identity: OutputIdentity::Connector(connector.to_owned()),
        name: connector.to_owned(),
        primary: false,
        geometry: MonitorGeometry {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        connectors: vec![connector.to_owned()],
        size_mm: (0, 0),
    }
}

#[test]
fn the_builtin_output_is_found_by_connector_not_by_enumeration_index() {
    for prefix in BUILTIN_CONNECTOR_PREFIXES {
        let builtin = connector_monitor(&format!("{prefix}-1"));
        let external = connector_monitor("HDMI-1");

        // The external output comes first: the built-in display is still the
        // embedded panel, never the first enumerated one.
        let monitors = vec![external.clone(), builtin.clone()];
        assert_eq!(builtin_output(&monitors), Some(builtin.identity.id()));

        // Re-ordering the outputs keeps the same answer.
        let reordered = vec![builtin.clone(), external.clone()];
        assert_eq!(builtin_output(&reordered), Some(builtin.identity.id()));
    }
}

#[test]
fn a_desktop_without_an_embedded_panel_has_no_builtin_output() {
    let monitors = vec![connector_monitor("DP-1"), connector_monitor("HDMI-1")];
    assert_eq!(builtin_output(&monitors), None);
    assert_eq!(builtin_output(&[]), None);
}

#[test]
fn a_monitor_driven_by_several_connectors_is_builtin_when_one_is_embedded() {
    let mut monitor = connector_monitor("DP-1");
    monitor.connectors = vec![
        "DP-1".to_owned(),
        format!("{}-2", BUILTIN_CONNECTOR_PREFIXES[0]),
    ];
    assert!(monitor.is_builtin());
    assert_eq!(
        builtin_output(&[monitor.clone()]),
        Some(monitor.identity.id())
    );
}

#[test]
fn a_panel_with_a_serial_bearing_edid_is_not_builtin_without_its_connector() {
    // The EDID identifies the panel, but nothing says it is the embedded one:
    // the connector list is what tells the built-in display apart.
    let mut monitor = connector_monitor("DP-1");
    monitor.identity = identity_for_output("Panel A", "DP-1", Some(&edid("DEL", 42, 7)));
    monitor.connectors = vec!["DP-1".to_owned()];
    assert!(!monitor.is_builtin());
}

#[test]
fn missing_edid_falls_back_to_connector_and_serial_zero_includes_connector() {
    assert_eq!(
        identity_for_output("Monitor A", "DP-1", None),
        OutputIdentity::Connector("DP-1".into())
    );
    let raw = edid("DEL", 42, 0);
    assert_eq!(
        identity_for_output("Monitor A", "DP-1", Some(&raw)),
        OutputIdentity::EdidWithoutSerial {
            monitor_name: "Monitor A".into(),
            manufacturer: "DEL".into(),
            product: 42,
            connector: "DP-1".into(),
        }
    );
    assert_ne!(
        identity_for_output("DP-1", "DP-1", Some(&raw)).id(),
        identity_for_output("DP-2", "DP-2", Some(&raw)).id()
    );
}

#[test]
fn monitor_order_does_not_change_identity() {
    let geometry = MonitorGeometry {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let a = ObservedMonitor {
        identity: OutputIdentity::Connector("DP-1".into()),
        name: "A".into(),
        primary: false,
        geometry,
        connectors: vec!["DP-1".into()],
        size_mm: (0, 0),
    };
    let b = ObservedMonitor {
        identity: OutputIdentity::Connector("HDMI-1".into()),
        name: "B".into(),
        primary: true,
        geometry,
        connectors: vec!["HDMI-1".into()],
        size_mm: (0, 0),
    };
    let mut one = vec![a.clone(), b.clone()];
    let mut two = vec![b, a];
    order_monitors(&mut one);
    order_monitors(&mut two);
    assert_eq!(one, two);
}

fn monitor(connector: &str, primary: bool, x: i32, y: i32) -> ObservedMonitor {
    ObservedMonitor {
        identity: OutputIdentity::Connector(connector.into()),
        name: connector.into(),
        primary,
        geometry: MonitorGeometry {
            x,
            y,
            width: 100,
            height: 100,
        },
        connectors: vec![connector.into()],
        size_mm: (0, 0),
    }
}

#[test]
fn spatial_order_ignores_primary_and_uses_identity_for_exact_position_ties() {
    let mut monitors = vec![
        monitor("Z", false, 100, 0),
        monitor("A", false, 0, 20),
        monitor("B", false, 0, 20),
        monitor("P", true, 50, 0),
    ];
    order_monitors(&mut monitors);
    assert_eq!(
        monitors
            .iter()
            .map(|m| m.identity.stable_key())
            .collect::<Vec<_>>(),
        vec![
            OutputKey::from_connector("A"),
            OutputKey::from_connector("B"),
            OutputKey::from_connector("P"),
            OutputKey::from_connector("Z"),
        ]
    );
}

#[test]
fn adding_monitor_preserves_existing_output_identities_and_spatial_relative_order() {
    let original = vec![
        monitor("right", false, 100, 0),
        monitor("left", false, 0, 0),
    ];
    let original_ids = original.iter().map(|m| m.identity.id()).collect::<Vec<_>>();
    let mut before = original.clone();
    order_monitors(&mut before);
    let mut after = original;
    after.push(monitor("middle", false, 50, 0));
    order_monitors(&mut after);
    let existing_after = after
        .iter()
        .filter(|m| m.identity != OutputIdentity::Connector("middle".into()))
        .map(|m| m.identity.id())
        .collect::<Vec<_>>();
    assert_eq!(
        before.iter().map(|m| m.identity.id()).collect::<Vec<_>>(),
        existing_after
    );
    assert!(
        original_ids
            .iter()
            .all(|id| after.iter().any(|m| m.identity.id() == *id))
    );
}

const ROOT_RECT: Rect = match Rect::new(0, 0, 1920, 1080) {
    Some(rect) => rect,
    None => panic!("valid root"),
};

/// One tick's output read through the cache, counting the server reads.
fn read_outputs(
    cache: &mut OutputCache,
    reads: &std::cell::Cell<u32>,
    server: &[ObservedMonitor],
) -> Result<Vec<ObservedMonitor>, &'static str> {
    cache.monitors(ROOT_RECT, || {
        reads.set(reads.get() + 1);
        Ok(server.to_vec())
    })
}

#[test]
fn outputs_are_read_once_until_a_randr_event_arrives() {
    let mut cache = OutputCache::default();
    let reads = std::cell::Cell::new(0);
    let server = vec![
        monitor("eDP-1", true, 0, 0),
        monitor("HDMI-1", false, 100, 0),
    ];

    for _tick in 0..2 {
        assert_eq!(
            read_outputs(&mut cache, &reads, &server),
            Ok(server.clone())
        );
    }
    assert_eq!(reads.get(), 1, "two ticks without a RandR event");
}

#[test]
fn a_randr_event_invalidates_the_output_cache() {
    let mut cache = OutputCache::default();
    let reads = std::cell::Cell::new(0);
    let before = vec![monitor("eDP-1", true, 0, 0)];
    let after = vec![
        monitor("eDP-1", true, 0, 0),
        monitor("HDMI-1", false, 100, 0),
    ];

    assert_eq!(
        read_outputs(&mut cache, &reads, &before),
        Ok(before.clone())
    );
    // What the decoder does for every selected RandR notification.
    cache.invalidate();
    assert_eq!(read_outputs(&mut cache, &reads, &after), Ok(after.clone()));
    assert_eq!(read_outputs(&mut cache, &reads, &after), Ok(after));
    assert_eq!(reads.get(), 2, "one read before and one after the event");
}

#[test]
fn a_failed_output_read_is_not_cached() {
    let mut cache = OutputCache::default();
    let reads = std::cell::Cell::new(0);
    let server = vec![monitor("eDP-1", true, 0, 0)];

    assert_eq!(
        cache.monitors(ROOT_RECT, || {
            reads.set(reads.get() + 1);
            Err("RandRGetMonitors failed")
        }),
        Err("RandRGetMonitors failed")
    );
    assert_eq!(
        read_outputs(&mut cache, &reads, &server),
        Ok(server.clone())
    );
    assert_eq!(
        reads.get(),
        2,
        "the tick after a failure asks the server again"
    );
}

/// A server whose sub-reads can fail one at a time.
struct FakeReads {
    fail: Option<&'static str>,
    edid: Option<Vec<u8>>,
    polls: std::cell::Cell<u32>,
    names: std::cell::RefCell<Vec<(u32, u32)>>,
}

impl FakeReads {
    fn new(fail: Option<&'static str>, edid: Option<Vec<u8>>) -> Self {
        Self {
            fail,
            edid,
            polls: std::cell::Cell::new(0),
            names: std::cell::RefCell::new(Vec::new()),
        }
    }
}

impl MonitorReads for FakeReads {
    type Error = &'static str;
    fn poll_outputs(&self) -> Result<u32, Self::Error> {
        self.polls.set(self.polls.get() + 1);
        match self.fail {
            Some("poll_outputs") => Err("RandRGetScreenResources failed"),
            _ => Ok(77),
        }
    }
    fn atom_name(&self, _atom: u32) -> Result<String, Self::Error> {
        match self.fail {
            Some("atom_name") => Err("GetAtomName failed"),
            _ => Ok("DP-1".to_owned()),
        }
    }
    fn output_name(&self, output: u32, config_timestamp: u32) -> Result<String, Self::Error> {
        self.names.borrow_mut().push((output, config_timestamp));
        match self.fail {
            Some("output_name") => Err("RandRGetOutputInfo failed"),
            _ => Ok(if output == 0x42 {
                "DP-1".to_owned()
            } else {
                format!("DP-{output}")
            }),
        }
    }
    fn edid(&self, _output: u32) -> Result<Option<Vec<u8>>, Self::Error> {
        match self.fail {
            Some("edid") => Err("RandRGetOutputProperty failed"),
            _ => Ok(self.edid.clone()),
        }
    }
}

fn monitor_info() -> x11rb::protocol::randr::MonitorInfo {
    x11rb::protocol::randr::MonitorInfo {
        name: 0x1f0,
        primary: true,
        automatic: true,
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        width_in_millimeters: 508,
        height_in_millimeters: 286,
        outputs: vec![0x42],
    }
}

#[test]
fn a_failed_monitor_sub_read_fails_the_whole_read() {
    for (fail, error) in [
        ("atom_name", "GetAtomName failed"),
        ("output_name", "RandRGetOutputInfo failed"),
        ("edid", "RandRGetOutputProperty failed"),
    ] {
        let reads = FakeReads::new(Some(fail), Some(edid("DEL", 0x4123, 77)));
        assert_eq!(
            observe_monitor(&monitor_info(), &reads, 77),
            Err(error),
            "a failed {fail} must not produce a degraded monitor"
        );
    }
}

#[test]
fn a_missing_edid_is_not_a_failure() {
    let reads = FakeReads::new(None, None);
    let observed = observe_monitor(&monitor_info(), &reads, 77).expect("no EDID is fine");
    assert_eq!(observed.identity, identity_for_output("DP-1", "DP-1", None));
    assert_eq!(observed.connectors, vec!["DP-1".to_owned()]);

    let reads = FakeReads::new(None, Some(edid("DEL", 0x4123, 77)));
    let observed = observe_monitor(&monitor_info(), &reads, 77).expect("EDID read");
    assert_eq!(
        observed.identity,
        identity_for_output("DP-1", "DP-1", Some(&edid("DEL", 0x4123, 77)))
    );
}

#[test]
fn the_hardware_is_polled_once_per_read_and_every_connector_read_once() {
    let reads = FakeReads::new(None, None);
    let mut second = monitor_info();
    second.x = 1920;
    second.outputs = vec![0x43, 0x44];
    let observed = observe_monitors(&[monitor_info(), second], &reads).expect("read");
    assert_eq!(observed.len(), 2);
    assert_eq!(reads.polls.get(), 1, "one hardware poll for the whole read");
    assert_eq!(
        *reads.names.borrow(),
        vec![(0x42, 77), (0x43, 77), (0x44, 77)],
        "every connector once, at the polled configuration"
    );
    let failed = FakeReads::new(Some("poll_outputs"), None);
    assert_eq!(
        observe_monitors(&[monitor_info()], &failed),
        Err("RandRGetScreenResources failed")
    );
}

#[test]
fn a_root_that_changed_forgets_the_cached_monitors() {
    let mut cache = OutputCache::default();
    let reads = std::cell::Cell::new(0);
    let server = vec![monitor("eDP-1", true, 0, 0)];
    read_outputs(&mut cache, &reads, &server).unwrap();
    read_outputs(&mut cache, &reads, &server).unwrap();
    assert_eq!(reads.get(), 1);
    // The root grew before its event was drained: the same tick reads.
    let grown = Rect::new(0, 0, 3840, 1080).unwrap();
    let read_again = cache.monitors(grown, || {
        reads.set(reads.get() + 1);
        Ok::<_, &str>(server.clone())
    });
    assert_eq!(read_again, Ok(server.clone()));
    assert_eq!(reads.get(), 2, "a different root is a new read");
    cache
        .monitors(grown, || -> Result<_, &str> {
            panic!("cached for the new root")
        })
        .unwrap();
}

#[test]
fn an_uncached_session_reads_the_outputs_every_time() {
    let mut cache = OutputCache::for_selection(Err("BadAccess"));
    let reads = std::cell::Cell::new(0);
    let server = vec![monitor("eDP-1", true, 0, 0)];
    for _ in 0..3 {
        read_outputs(&mut cache, &reads, &server).unwrap();
    }
    assert_eq!(reads.get(), 3, "without RandR events nothing may be cached");
}

#[test]
fn a_degraded_monitor_keeps_the_edid_identity_of_its_output() {
    let panel = edid("DEL", 0x4123, 77);
    let monitor = monitor_for_output(
        "DP-1",
        Some(&panel),
        Some(Rect::new(0, 0, 1920, 1080).unwrap()),
        true,
        (0, 0),
    )
    .expect("geometry-backed output");
    assert_eq!(
        monitor.identity,
        identity_for_output("DP-1", "DP-1", Some(&panel)),
        "the EDID read for the output is not thrown away"
    );
    assert_eq!(
        monitor.identity.id(),
        identity_for_output("DP-1", "DP-1", Some(&panel)).id()
    );
    assert_eq!(monitor.geometry.width, 1920);
    assert!(monitor.primary);
}

#[test]
fn a_logical_monitor_reports_the_server_millimetres() {
    let reads = FakeReads::new(None, None);
    let observed = observe_monitor(&monitor_info(), &reads, 77).expect("read");
    assert_eq!(
        observed.physical_size(),
        PhysicalSize::Reported {
            width_mm: 508,
            height_mm: 286
        }
    );
}

#[test]
fn a_degraded_monitor_reports_its_output_millimetres_or_implausible() {
    let frame = Some(Rect::new(0, 0, 1080, 1920).unwrap());
    let portrait = monitor_for_output("DP-1", None, frame, true, (527, 296)).expect("monitor");
    assert_eq!(
        portrait.physical_size(),
        PhysicalSize::Reported {
            width_mm: 296,
            height_mm: 527
        },
        "the millimetres follow the rotated frame"
    );
    let virtual_machine =
        monitor_for_output("Virtual-1", None, frame, true, (0, 0)).expect("monitor");
    assert_eq!(
        virtual_machine.physical_size(),
        PhysicalSize::Unknown(PhysicalUnknown::Implausible)
    );
}

#[test]
fn an_output_without_geometry_is_not_observed() {
    assert!(monitor_for_output("DP-1", None, None, false, (527, 296)).is_none());
}

#[test]
fn output_rotations_are_cached_until_invalidation_or_root_change() {
    let mut cache = OutputCache::default();
    let reads = std::cell::Cell::new(0);
    let output_a = OutputId::new(10);
    let output_b = OutputId::new(20);
    let server = vec![
        (output_a, Rotation::Rotate90),
        (output_b, Rotation::Rotate270),
    ];

    // First read populates cache
    let r1 = cache.rotations(ROOT_RECT, || {
        reads.set(reads.get() + 1);
        Ok::<_, &'static str>(server.clone())
    });
    assert_eq!(r1, Ok(server.clone()));
    assert_eq!(reads.get(), 1);

    // Second tick served from cache
    let r2 = cache.rotations(ROOT_RECT, || {
        reads.set(reads.get() + 1);
        Ok::<_, &'static str>(server.clone())
    });
    assert_eq!(r2, Ok(server.clone()));
    assert_eq!(reads.get(), 1, "served from cache");

    // Invalidation clears rotations
    cache.invalidate();
    let r3 = cache.rotations(ROOT_RECT, || {
        reads.set(reads.get() + 1);
        Ok::<_, &'static str>(server.clone())
    });
    assert_eq!(r3, Ok(server.clone()));
    assert_eq!(reads.get(), 2, "read after invalidation");

    // Root geometry change clears rotations
    let new_root = Rect::new(0, 0, 2560, 1440).unwrap();
    let r4 = cache.rotations(new_root, || {
        reads.set(reads.get() + 1);
        Ok::<_, &'static str>(vec![(output_a, Rotation::Rotate180)])
    });
    assert_eq!(r4, Ok(vec![(output_a, Rotation::Rotate180)]));
    assert_eq!(reads.get(), 3, "read after root change");
}
