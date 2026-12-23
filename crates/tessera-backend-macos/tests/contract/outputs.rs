// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

// ── macOS-SCALE: backingScaleFactor is exposed via OutputGeometry::scale without multiplying ─

#[test]
fn a_retina_display_at_2x_scale_exposes_its_scale_without_multiplying_work_area() {
    use tessera_backend::facets::{OutputEnumeration, OutputGeometry};
    use tessera_core::geometry::RationalScale;

    let output_id = tessera_backend::facets::OutputId::from_stable_key("retina-4k");
    // visibleFrame in AppKit is already in points (logical coordinates): 1920x1055 points on a 4K panel.
    let full = Rect::new(0, 0, 1920, 1080).expect("full");
    let visible = Rect::new(0, 25, 1920, 1055).expect("visible");
    let scale_2x = RationalScale::new(2, 1).expect("2x");

    let client = Arc::new(MockAxClient::with_display(
        output_id,
        "Retina 4K",
        full,
        visible,
        true,
        Ok(scale_2x),
    ));
    let session = MacOsAxSession::new(client);

    // 1. OutputGeometry::scale reports the exact 2x backingScaleFactor.
    let reported_scale = session.scale(output_id).expect("scale");
    assert_eq!(reported_scale, scale_2x);

    // 2. OutputGeometry::work_area is NOT multiplied by 2x: it remains in points (1920x1055, not 3840x2110).
    let reported_work = session.work_area(output_id).expect("work area");
    assert_eq!(reported_work, visible);

    // 3. OutputEnumeration::outputs also delivers the frame in points.
    let outputs = session.outputs().expect("outputs");
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0].frame, Some(full));
}

#[test]
fn an_unreadable_display_scale_fails_scale_alone_and_keeps_the_inventory() {
    use tessera_backend::facets::{OutputEnumeration, OutputGeometry};
    use tessera_backend_macos::error::DisplayReadError;

    let output_id = tessera_backend::facets::OutputId::from_stable_key("unreadable-scale");
    let full = Rect::new(0, 0, 1920, 1080).expect("full");
    let visible = Rect::new(0, 25, 1920, 1055).expect("visible");

    let client = Arc::new(MockAxClient::with_display(
        output_id,
        "Unreadable",
        full,
        visible,
        true,
        Err(DisplayReadError::MalformedScale(f64::NAN)),
    ));
    let session = MacOsAxSession::new(client);

    // The scale is never substituted with 1x: it fails with a typed error.
    assert!(
        matches!(
            session.scale(output_id),
            Err(tessera_backend::BackendError::Malformed { .. })
        ),
        "a malformed backing scale must surface as BackendError::Malformed"
    );
    // The inventory and the work area still come through.
    assert_eq!(session.work_area(output_id).expect("work area"), visible);
    assert_eq!(session.outputs().expect("outputs").len(), 1);
}

pub(crate) fn display(
    key: &str,
    full: Rect,
    builtin: bool,
    uuid: Option<&str>,
) -> tessera_backend_macos::client::AxDisplaySnapshot {
    tessera_backend_macos::client::AxDisplaySnapshot {
        size_mm: (0, 0),
        output_id: tessera_backend::facets::OutputId::from_stable_key(key),
        name: key.to_owned(),
        full_area: full,
        work_area: Ok(full),
        primary: builtin,
        scale: Ok(tessera_core::geometry::RationalScale::ONE),
        builtin,
        rotation: Ok(tessera_core::geometry::Rotation::Normal),
        edid_numbers: tessera_backend::Redacted::default(),
        uuid: uuid.map(str::to_owned),
    }
}

#[test]
fn coregraphics_millimetres_reach_the_output_checked_against_the_backing_scale() {
    use tessera_backend::facets::OutputEnumeration;
    use tessera_core::geometry::RationalScale;
    use tessera_core::{PhysicalSize, PhysicalUnknown};
    let full = Rect::new(0, 0, 1512, 982).unwrap();
    let mut panel = display("internal", full, true, Some("A"));
    panel.scale = Ok(RationalScale::new(2, 1).expect("2x"));
    panel.size_mm = (302, 196);
    let mut unscaled = display(
        "odd",
        Rect::new(1512, 0, 1920, 1080).unwrap(),
        false,
        Some("B"),
    );
    unscaled.scale = Err(tessera_backend_macos::error::DisplayReadError::OffMainThread);
    unscaled.size_mm = (527, 296);
    let mut virtual_display = display(
        "virtual",
        Rect::new(0, 982, 1920, 1080).unwrap(),
        false,
        Some("C"),
    );
    virtual_display.size_mm = (0, 0);
    let client = Arc::new(MockAxClient::default());
    client.set_displays(vec![panel, unscaled, virtual_display]);
    let sizes: Vec<_> = MacOsAxSession::new(client)
        .outputs()
        .expect("outputs")
        .into_iter()
        .map(|output| (output.name, output.physical_size))
        .collect();
    assert_eq!(
        sizes,
        vec![
            (
                "internal".to_owned(),
                PhysicalSize::Reported {
                    width_mm: 302,
                    height_mm: 196
                }
            ),
            (
                "odd".to_owned(),
                PhysicalSize::Unknown(PhysicalUnknown::NotProvided)
            ),
            (
                "virtual".to_owned(),
                PhysicalSize::Unknown(PhysicalUnknown::Implausible)
            ),
        ]
    );
}

#[test]
fn the_builtin_display_is_the_one_coregraphics_calls_builtin() {
    use tessera_backend::registry::SessionDriver;
    let internal = display(
        "internal",
        Rect::new(0, 0, 1512, 982).unwrap(),
        true,
        Some("A"),
    );
    let external = display(
        "external",
        Rect::new(1512, 0, 2560, 1440).unwrap(),
        false,
        Some("B"),
    );
    let client = Arc::new(MockAxClient::default());
    // The external listed first: the answer never follows the enumeration order.
    client.set_displays(vec![external.clone(), internal.clone()]);
    let session = MacOsAxSession::new(client);
    assert_eq!(session.builtin_output(), Some(internal.output_id));
}

#[test]
fn no_builtin_display_means_no_builtin_output() {
    use tessera_backend::registry::SessionDriver;
    let client = Arc::new(MockAxClient::default());
    client.set_displays(vec![display(
        "external",
        Rect::new(0, 0, 2560, 1440).unwrap(),
        false,
        Some("B"),
    )]);
    assert_eq!(MacOsAxSession::new(client).builtin_output(), None);
}

#[test]
fn the_storage_key_is_the_display_uuid_and_the_old_display_id_key_is_a_legacy_alias() {
    use tessera_backend::registry::SessionDriver;
    let internal = display(
        "internal",
        Rect::new(0, 0, 1512, 982).unwrap(),
        true,
        Some("37D8832A-2D66-02CA-B9F7-8F30A301B230"),
    );
    let id = internal.output_id;
    let no_uuid = display("odd", Rect::new(0, 0, 100, 100).unwrap(), false, None);
    let odd = no_uuid.output_id;
    let client = Arc::new(MockAxClient::default());
    client.set_displays(vec![internal, no_uuid]);
    let session = MacOsAxSession::new(client);
    let key = session.output_storage_key(id).expect("a key");
    // A display UUID fixture, not a secret.
    assert_eq!(key.key, "37D8832A-2D66-02CA-B9F7-8F30A301B230"); // gitleaks:allow
    assert_eq!(
        key.names,
        [key.key.clone(), format!("Display {}", id.raw())]
    );
    // Without a UUID the output keeps its name as the key rather than a made-up identity.
    assert_eq!(session.output_storage_key(odd), None);
}

/// The keys that earlier builds wrote are still read, after the UUID.
#[test]
fn the_handle_is_the_display_uuid_with_the_older_keys_beside_it() {
    use tessera_backend::registry::SessionDriver;
    const UUID: &str = "9AA1B2C3-0000-4000-8000-000000000001";
    let frame = Rect::new(0, 0, 1512, 982).unwrap();
    let known = display("Studio Display", frame, true, Some(UUID));
    let no_uuid = display("odd", frame, false, None);
    let (id, odd) = (known.output_id, no_uuid.output_id);
    let client = Arc::new(MockAxClient::default());
    client.set_displays(vec![known, no_uuid]);
    let session = MacOsAxSession::new(client);
    assert_eq!(
        session.output_handle(id),
        Some(tessera_backend::OutputHandle {
            handle: UUID.into(),
            older_keys: vec![format!("Display {}", id.raw()), "Studio Display".into()],
        })
    );
    let handle = session.output_handle(odd).expect("a handle");
    assert_eq!(handle.handle, "odd");
    assert_eq!(
        handle.older_keys,
        [format!("Display {}", odd.raw()), "odd".to_owned()]
    );
}

#[test]
fn an_output_without_a_readable_work_area_has_no_work_area_and_is_read_again() {
    use tessera_backend::facets::OutputGeometry;
    use tessera_backend_macos::error::DisplayReadError;
    let mut stale = display("stale", Rect::new(0, 0, 1920, 1080).unwrap(), true, None);
    let id = stale.output_id;
    stale.work_area = Err(DisplayReadError::OffMainThread);
    let client = Arc::new(MockAxClient::default());
    client.set_displays(vec![stale.clone()]);
    let session = MacOsAxSession::new(client.clone());
    // Never the full screen: the output is told it has no usable area.
    assert!(session.work_area(id).is_err());
    // The failed read is not remembered: once AppKit catches up, the next call sees it.
    let mut fresh = stale;
    fresh.work_area = Ok(Rect::new(0, 25, 1920, 1055).unwrap());
    client.set_displays(vec![fresh.clone()]);
    assert_eq!(session.work_area(id).unwrap(), fresh.work_area.unwrap());
}

#[test]
fn the_rotation_of_a_display_is_reported_and_an_odd_one_is_an_error() {
    use tessera_backend::facets::OutputGeometry;
    use tessera_core::geometry::Rotation;
    let mut tall = display("tall", Rect::new(0, 0, 1080, 1920).unwrap(), false, None);
    let id = tall.output_id;
    tall.rotation = Ok(Rotation::Rotate90);
    let client = Arc::new(MockAxClient::default());
    client.set_displays(vec![tall.clone()]);
    let session = MacOsAxSession::new(client.clone());
    assert_eq!(session.rotation(id).unwrap(), Rotation::Rotate90);
    tall.rotation = Err(tessera_backend_macos::error::DisplayReadError::MalformedRotation(45.0));
    client.set_displays(vec![tall]);
    // The cache holds the first read until an event; a new session reads the error.
    let again = MacOsAxSession::new(client);
    assert!(again.rotation(id).is_err());
}

#[test]
fn the_macos_adapter_says_the_window_server_keeps_windows_out_of_the_menu_bar() {
    use tessera_backend::facets::{OutputGeometry, WorkAreaSource};
    assert_eq!(
        MacOsAxSession::new(Arc::new(MockAxClient::default())).work_area_source(),
        WorkAreaSource::PlatformEnforcedReservation
    );
}

#[cfg(unix)]
#[test]
fn an_observed_notification_wakes_the_session_wake_fd_and_events_drains_it() {
    use std::os::fd::AsFd;
    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    let session = MacOsAxSession::new(Arc::clone(&client));
    let fd = session
        .wake_fd()
        .expect("trusted session with observation exposes a wake_fd");
    assert!(tessera_backend_test_support::contract::session_violations(&session).is_empty());

    client.emit(tessera_backend_macos::AxNotification::DisplaysReconfigured);

    let dup = fd.as_fd().try_clone_to_owned().expect("dup");
    let mut stream = std::os::unix::net::UnixStream::from(dup);
    stream.set_nonblocking(true).expect("nonblocking");

    // The observer woke the descriptor: one byte is readable before any drain.
    let mut buf = [0_u8; 1];
    assert_eq!(
        std::io::Read::read(&mut stream, &mut buf).expect("the notification woke the fd"),
        1
    );

    // Wake it again, then `events` must drain it back to quiet.
    client.emit(tessera_backend_macos::AxNotification::DisplaysReconfigured);
    // The inventory worker the notification asked for wakes the loop once it publishes (the
    // tick owes it); let it finish so that wake is not mistaken for one `events` left behind.
    assert!(session.wait_inventory_idle(std::time::Instant::now() + Duration::from_secs(5)));
    let events = session.events().expect("events drain");
    assert_eq!(
        events,
        vec![BackendEvent::OutputsChanged, BackendEvent::OutputsChanged]
    );
    assert_eq!(
        std::io::Read::read(&mut stream, &mut buf)
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[cfg(unix)]
#[test]
fn an_untrusted_session_without_observation_has_no_wake_fd() {
    // Hotkey presses also need the wake pipe, so only a client without a registrar has none.
    let client = Arc::new(MockAxClient::without_hotkeys());
    client.set_trusted(false);
    let session = MacOsAxSession::new(client);
    assert!(session.wake_fd().is_none());
}

#[test]
fn displays_cache_serves_output_geometry_and_invalidates_on_displays_reconfigured() {
    use tessera_backend::facets::{OutputEnumeration, OutputGeometry};
    use tessera_backend_macos::AxNotification;

    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    let session = MacOsAxSession::new(client.clone());

    // Initial state: 0 calls to client.displays().
    assert_eq!(client.displays_calls(), 0);

    // 1. OutputEnumeration::outputs populates the cache.
    let outputs = session.outputs().expect("outputs");
    assert_eq!(outputs.len(), 1);
    let output_id = outputs[0].output;
    assert_eq!(
        client.displays_calls(),
        1,
        "outputs() must populate the cache on first read"
    );

    // 2. OutputGeometry queries must hit the cache without calling client.displays().
    let _work = session.work_area(output_id).expect("work area");
    let _scale = session.scale(output_id).expect("scale");
    let _outputs_again = session.outputs().expect("outputs again");
    assert_eq!(
        client.displays_calls(),
        1,
        "subsequent OutputGeometry and OutputEnumeration queries must reuse cached displays"
    );

    // 3. Emitting AxNotification::DisplaysReconfigured invalidates the cache.
    client.emit(AxNotification::DisplaysReconfigured);
    let events = session.events().expect("events");
    assert_eq!(events, vec![BackendEvent::OutputsChanged]);

    // Next query must fetch fresh displays from client.
    let _work_fresh = session.work_area(output_id).expect("work area after event");
    assert_eq!(
        client.displays_calls(),
        2,
        "DisplaysReconfigured notification must invalidate displays cache"
    );

    // And subsequent queries cache again.
    let _scale_fresh = session.scale(output_id).expect("scale after event");
    assert_eq!(client.displays_calls(), 2);
}

#[test]
fn displays_cache_invalidates_on_session_invalidated() {
    use tessera_backend::facets::OutputEnumeration;

    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    let session = MacOsAxSession::new(client.clone());

    // 1. OutputEnumeration::outputs populates the cache.
    let outputs = session.outputs().expect("outputs");
    assert_eq!(outputs.len(), 1);
    assert_eq!(client.displays_calls(), 1);

    // 2. Subsequent queries hit cache.
    let _ = session.outputs().expect("outputs again");
    assert_eq!(client.displays_calls(), 1);

    // 3. TCC trust revocation triggers SessionInvalidated and invalidates cache.
    client.set_trusted(false);
    let events = session.events().expect("events");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, BackendEvent::SessionInvalidated { .. }))
    );

    // Next query must fetch fresh displays from client.
    let _ = session.outputs().expect("outputs after invalidation");
    assert_eq!(
        client.displays_calls(),
        2,
        "SessionInvalidated must invalidate displays cache"
    );
}
