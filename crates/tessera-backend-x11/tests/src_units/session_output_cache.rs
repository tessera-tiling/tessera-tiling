// SPDX-License-Identifier: GPL-3.0-or-later
//! The wiring of the output cache: the take/read/restore of the session and
//! the events that invalidate it. `randr.rs` tests the cache itself.

use std::cell::{Cell, RefCell};

use x11rb::protocol::Event;
use x11rb::protocol::randr::{
    CrtcChange, Notify, NotifyData, NotifyEvent, OutputProperty, ScreenChangeNotifyEvent,
};
use x11rb::protocol::xproto::{ConfigureNotifyEvent, Property};

use tessera_backend::OutputId;
use tessera_backend_x11::session_internals::{
    SessionInner, changes_outputs, read_cached_monitors, read_cached_rotations,
};
use tessera_backend_x11::xfwm4::randr::{MonitorGeometry, ObservedMonitor, identity_for_output};
use tessera_core::geometry::Rotation;

const ROOT: u32 = 0x1a2;
const EDID: u32 = 0x118;

const ROOT_RECT: tessera_core::geometry::Rect =
    match tessera_core::geometry::Rect::new(0, 0, 1920, 1080) {
        Some(rect) => rect,
        None => panic!("valid root"),
    };

fn monitor(name: &str) -> ObservedMonitor {
    ObservedMonitor {
        identity: identity_for_output(name, name, None),
        name: name.to_owned(),
        primary: true,
        geometry: MonitorGeometry {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        connectors: vec![name.to_owned()],
        size_mm: (0, 0),
    }
}

fn configure(window: u32) -> Event {
    Event::ConfigureNotify(ConfigureNotifyEvent {
        response_type: 22,
        sequence: 0,
        event: window,
        window,
        above_sibling: 0,
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        border_width: 0,
        override_redirect: false,
    })
}

fn screen_change() -> Event {
    Event::RandrScreenChangeNotify(ScreenChangeNotifyEvent {
        response_type: 89,
        rotation: Default::default(),
        sequence: 0,
        timestamp: 0,
        config_timestamp: 0,
        root: ROOT,
        request_window: ROOT,
        size_id: 0,
        subpixel_order: Default::default(),
        width: 1920,
        height: 1080,
        mwidth: 508,
        mheight: 286,
    })
}

fn randr_notify() -> Event {
    Event::RandrNotify(NotifyEvent {
        response_type: 90,
        sub_code: Notify::CRTC_CHANGE,
        sequence: 0,
        u: NotifyData::from(CrtcChange {
            timestamp: 0,
            window: ROOT,
            crtc: 0,
            mode: 0,
            rotation: Default::default(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }),
    })
}

/// One tick's output read through the session cache, counting the reads.
fn read(inner: &RefCell<SessionInner>, reads: &Cell<u32>) -> Result<Vec<ObservedMonitor>, ()> {
    read_cached_monitors(inner, ROOT_RECT, || {
        reads.set(reads.get() + 1);
        Ok(vec![monitor("eDP-1")])
    })
}

#[test]
fn the_session_keeps_the_outputs_it_read_until_an_invalidation() {
    let inner = RefCell::new(SessionInner::default());
    let reads = Cell::new(0);

    assert_eq!(read(&inner, &reads), Ok(vec![monitor("eDP-1")]));
    assert_eq!(read(&inner, &reads), Ok(vec![monitor("eDP-1")]));
    assert_eq!(reads.get(), 1, "the second tick is served from the session");

    inner.borrow_mut().outputs.invalidate();
    assert_eq!(read(&inner, &reads), Ok(vec![monitor("eDP-1")]));
    assert_eq!(reads.get(), 2, "an invalidation makes the next tick read");
    assert!(
        inner.try_borrow_mut().is_ok(),
        "no borrow outlives the read"
    );
}

#[test]
fn a_failed_read_leaves_the_session_cache_empty() {
    let inner = RefCell::new(SessionInner::default());
    let result: Result<_, &str> = read_cached_monitors(&inner, ROOT_RECT, || Err("boom"));
    assert_eq!(result, Err("boom"));
    let reads = Cell::new(0);
    assert_eq!(read(&inner, &reads), Ok(vec![monitor("eDP-1")]));
    assert_eq!(reads.get(), 1);
}

/// An `OutputProperty` notification for `atom` on an output.
fn output_property(atom: u32) -> Event {
    Event::RandrNotify(NotifyEvent {
        response_type: 90,
        sub_code: Notify::OUTPUT_PROPERTY,
        sequence: 0,
        u: NotifyData::from(OutputProperty {
            window: ROOT,
            output: 60,
            atom,
            timestamp: 0,
            status: Property::NEW_VALUE,
        }),
    })
}

#[test]
fn only_the_events_that_can_change_the_outputs_invalidate_them() {
    assert!(changes_outputs(&screen_change(), ROOT, EDID));
    assert!(changes_outputs(&randr_notify(), ROOT, EDID));
    // `xrandr --setmonitor` and `--delmonitor` send only this one.
    assert!(changes_outputs(&configure(ROOT), ROOT, EDID));
    assert!(
        !changes_outputs(&configure(0x77), ROOT, EDID),
        "a client window"
    );
    assert!(!changes_outputs(&Event::Unknown(vec![0; 32]), ROOT, EDID));
}

/// The monitor identity reads only the `EDID` property. A backlight step
/// changes another one on every press, and each invalidation costs a hardware
/// probe (`outputs.rs` `screen_resources`).
#[test]
fn only_an_edid_property_change_invalidates_the_outputs() {
    const BACKLIGHT: u32 = 0x170;
    assert!(changes_outputs(&output_property(EDID), ROOT, EDID));
    assert!(!changes_outputs(&output_property(BACKLIGHT), ROOT, EDID));
}

#[test]
fn an_observed_output_event_invalidates_the_session_cache() {
    for (name, event) in [
        ("screen change", screen_change()),
        ("randr notify", randr_notify()),
        ("root configure", configure(ROOT)),
        ("edid change", output_property(EDID)),
    ] {
        let inner = RefCell::new(SessionInner::default());
        let reads = Cell::new(0);
        read(&inner, &reads).unwrap();
        inner.borrow_mut().observe_event(&event, ROOT, EDID);
        read(&inner, &reads).unwrap();
        assert_eq!(reads.get(), 2, "{name} must force a new read");
    }

    for (name, event) in [
        ("client configure", configure(0x77)),
        ("backlight change", output_property(0x170)),
    ] {
        let inner = RefCell::new(SessionInner::default());
        let reads = Cell::new(0);
        read(&inner, &reads).unwrap();
        inner.borrow_mut().observe_event(&event, ROOT, EDID);
        read(&inner, &reads).unwrap();
        assert_eq!(reads.get(), 1, "a {name} keeps the cache");
    }
}

#[test]
fn a_new_root_makes_the_session_read_the_outputs_again() {
    let inner = RefCell::new(SessionInner::default());
    let reads = Cell::new(0);
    read(&inner, &reads).unwrap();
    // The live root no longer matches the one the outputs were read with,
    // and its event is not drained yet: the same tick reads them again.
    let grown = tessera_core::geometry::Rect::new(0, 0, 3840, 1080).unwrap();
    let result: Result<_, ()> = read_cached_monitors(&inner, grown, || {
        reads.set(reads.get() + 1);
        Ok(vec![monitor("eDP-1"), monitor("HDMI-1")])
    });
    assert_eq!(result.unwrap().len(), 2);
    assert_eq!(reads.get(), 2);
}

fn screen_change_with_rotation(rotation: x11rb::protocol::randr::Rotation) -> Event {
    Event::RandrScreenChangeNotify(ScreenChangeNotifyEvent {
        response_type: 89,
        rotation,
        sequence: 0,
        timestamp: 0,
        config_timestamp: 0,
        root: ROOT,
        request_window: ROOT,
        size_id: 0,
        subpixel_order: Default::default(),
        width: 1080,
        height: 1920,
        mwidth: 286,
        mheight: 508,
    })
}

fn randr_notify_with_rotation(rotation: x11rb::protocol::randr::Rotation) -> Event {
    Event::RandrNotify(NotifyEvent {
        response_type: 90,
        sub_code: Notify::CRTC_CHANGE,
        sequence: 0,
        u: NotifyData::from(CrtcChange {
            timestamp: 0,
            window: ROOT,
            crtc: 0,
            mode: 0,
            rotation,
            x: 0,
            y: 0,
            width: 1080,
            height: 1920,
        }),
    })
}

#[test]
fn non_default_rotation_events_invalidate_the_session_cache() {
    use x11rb::protocol::randr::Rotation as X11Rotation;

    for (name, event) in [
        (
            "screen change 90 deg",
            screen_change_with_rotation(X11Rotation::ROTATE90),
        ),
        (
            "screen change 180 deg",
            screen_change_with_rotation(X11Rotation::ROTATE180),
        ),
        (
            "screen change 270 deg",
            screen_change_with_rotation(X11Rotation::ROTATE270),
        ),
        (
            "crtc change 90 deg",
            randr_notify_with_rotation(X11Rotation::ROTATE90),
        ),
        (
            "crtc change 180 deg",
            randr_notify_with_rotation(X11Rotation::ROTATE180),
        ),
        (
            "crtc change 270 deg",
            randr_notify_with_rotation(X11Rotation::ROTATE270),
        ),
    ] {
        let inner = RefCell::new(SessionInner::default());
        let reads = Cell::new(0);
        read(&inner, &reads).unwrap();
        inner.borrow_mut().observe_event(&event, ROOT, EDID);
        read(&inner, &reads).unwrap();
        assert_eq!(reads.get(), 2, "{name} must force a new read");
    }
}

#[test]
fn output_rotations_are_cached_through_session_inner() {
    let inner = RefCell::new(SessionInner::default());
    let reads = Cell::new(0);
    let output_id = OutputId::new(42);

    let read_rotations = |expected_rot: Rotation| {
        read_cached_rotations(&inner, ROOT_RECT, || {
            reads.set(reads.get() + 1);
            Ok::<_, ()>(vec![(output_id, expected_rot)])
        })
    };

    assert_eq!(
        read_rotations(Rotation::Rotate90),
        Ok(vec![(output_id, Rotation::Rotate90)])
    );
    assert_eq!(reads.get(), 1, "first tick reads rotations");

    // Second tick served from session cache
    assert_eq!(
        read_rotations(Rotation::Rotate90),
        Ok(vec![(output_id, Rotation::Rotate90)])
    );
    assert_eq!(reads.get(), 1, "second tick served from cache");

    // Event invalidates rotations in session cache
    use x11rb::protocol::randr::Rotation as X11Rotation;
    inner.borrow_mut().observe_event(
        &screen_change_with_rotation(X11Rotation::ROTATE270),
        ROOT,
        EDID,
    );
    assert_eq!(
        read_rotations(Rotation::Rotate270),
        Ok(vec![(output_id, Rotation::Rotate270)])
    );
    assert_eq!(reads.get(), 2, "read after rotation event");
}
