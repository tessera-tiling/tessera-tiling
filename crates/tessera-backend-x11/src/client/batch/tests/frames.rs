// SPDX-License-Identifier: GPL-3.0-or-later
//! The frames a tick reports, with client-side and window-manager extents.

use super::*;

#[test]
fn a_client_side_decorated_window_reports_its_visible_frame() {
    let atoms = atoms();
    let mut transport = FakeTransport::new(atoms.clone());
    transport.normal_window(100, 0, "Gtk4");
    transport
        .properties
        .insert((100, atoms.net_frame_extents), cardinals(&[0, 0, 0, 0]));
    transport
        .properties
        .insert((100, atoms.gtk_frame_extents), cardinals(&[51, 51, 51, 51]));
    transport.sizes.insert(100, (1062, 841));
    transport.positions.insert(100, (949, -51));
    let mut atom_names = HashMap::new();
    let collected =
        collect(&mut transport, &plan(vec![100], &atoms), &mut atom_names).expect("tick");
    let info = window_info(
        &collected.windows,
        &collected.metadata,
        WindowId::new(100),
        WorkspaceId::new(0),
        &[],
        &atoms,
    )
    .expect("inventory")
    .expect("managed window");

    // The shadow is not part of the tiled frame, as in xfwm4's own tiling.
    assert_eq!(info.frame, Rect::new(1000, 0, 960, 739).unwrap());
    assert_eq!(info.client, Rect::new(949, -51, 1062, 841).unwrap());
}

/// The frame of one window whose `_GTK_FRAME_EXTENTS` is `gtk`, with the
/// decorations [`FRAMED`] around it.
fn frame_with_gtk_extents(gtk: Property) -> Result<Option<WindowInfo>, BackendError> {
    let atoms = atoms();
    let mut transport = FakeTransport::new(atoms.clone());
    transport.normal_window(100, 0, "Gtk");
    transport
        .properties
        .insert((100, atoms.net_frame_extents), cardinals(&[2, 2, 30, 2]));
    transport
        .properties
        .insert((100, atoms.gtk_frame_extents), gtk);
    transport.sizes.insert(100, (600, 400));
    transport.positions.insert(100, (100, 100));
    let mut atom_names = HashMap::new();
    let collected =
        collect(&mut transport, &plan(vec![100], &atoms), &mut atom_names).expect("tick");
    window_info(
        &collected.windows,
        &collected.metadata,
        WindowId::new(100),
        WorkspaceId::new(0),
        &[],
        &atoms,
    )
}

#[test]
fn gtk_frame_extents_of_another_type_or_format_are_ignored_like_xfwm4() {
    // xfwm4-4.20.0 reads the property only as `CARDINAL` in format 32
    // (`getCardinalList`, `src/hints.c:511-513`, `:527`): any other is no
    // client-side decoration, and the server frame counts.
    let decorated = Rect::new(98, 70, 604, 432).unwrap();
    for gtk in [
        Property {
            type_: 4,
            ..cardinals(&[51, 51, 51, 51])
        },
        Property {
            type_: 6,
            format: 8,
            bytes: vec![51; 4],
        },
    ] {
        let info = frame_with_gtk_extents(gtk.clone())
            .expect("not malformed")
            .expect("managed window");
        assert_eq!(info.frame, decorated, "{gtk:?}");
    }
}

#[test]
fn gtk_frame_extents_beyond_i32_are_client_side_not_malformed() {
    // xfwm4 casts each value to `int` (`src/client.c:4408-4411`): the
    // window is client-side decorated, and a margin no frame can have
    // counts as zero, so the client is the frame.
    let info = frame_with_gtk_extents(cardinals(&[u32::MAX, 0x8000_0000, 0, 0]))
        .expect("not malformed")
        .expect("managed window");
    assert_eq!(info.frame, Rect::new(100, 100, 600, 400).unwrap());
}

#[test]
fn an_absent_frame_extents_property_is_reported_as_unknown_not_zero() {
    let atoms = atoms();
    let mut transport = FakeTransport::new(atoms.clone());
    transport.normal_window(100, 0, "Firefox");
    transport.normal_window(101, 0, "Xterm");
    transport.normal_window(102, 0, "Undecorated");
    // xfwm4 4.20.0 writes `_NET_FRAME_EXTENTS` on every framed client,
    // with explicit zeros when it is undecorated (`src/client.c:2035`,
    // `src/hints.c:568-582`). An absent property is therefore an anomaly
    // (a race with the framing), not an undecorated client: unknown.
    transport.properties.remove(&(101, atoms.net_frame_extents));
    transport
        .properties
        .insert((102, atoms.net_frame_extents), cardinals(&[0, 0, 0, 0]));
    let mut atom_names = HashMap::new();
    let collected = collect(
        &mut transport,
        &plan(vec![100, 101, 102], &atoms),
        &mut atom_names,
    )
    .expect("tick");
    let info = |client: u64| {
        window_info(
            &collected.windows,
            &collected.metadata,
            WindowId::new(client),
            WorkspaceId::new(0),
            &[],
            &atoms,
        )
        .expect("inventory")
        .expect("managed window")
    };

    assert_eq!(info(100).extents, Some(FrameExtents::new(1, 2, 3, 4)));
    assert_eq!(info(101).extents, None, "absent is unknown");
    assert_eq!(
        info(102).extents,
        Some(FrameExtents::default()),
        "explicit zeros are a known undecorated client"
    );
    // Geometry still needs a number: with the extents unknown the frame
    // is computed as if undecorated, exactly as for the explicit zeros.
    assert_eq!(info(101).frame, info(102).frame);
    assert_eq!(info(101).client, info(102).client);
}
