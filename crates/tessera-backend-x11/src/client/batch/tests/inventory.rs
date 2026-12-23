// SPDX-License-Identifier: GPL-3.0-or-later
//! Which windows a tick reports, and what a bad reply drops.

use super::*;
use crate::session::inventory::ClientRead;

/// `window_info` for a collected tick, with no outputs.
fn info(
    tick: &Collected,
    id: WindowId,
    active: WorkspaceId,
    atoms: &Atoms,
) -> Result<Option<WindowInfo>, BackendError> {
    window_info(&tick.windows, &tick.metadata, id, active, &[], atoms)
}

/// Ids of the `clients` that the inventory lists, in order.
fn managed_ids(tick: &Collected, clients: &[u32], active: u32, atoms: &Atoms) -> Vec<WindowId> {
    clients
        .iter()
        .filter_map(|client| {
            info(
                tick,
                WindowId::new(u64::from(*client)),
                WorkspaceId::new(active),
                atoms,
            )
            .expect("inventory")
            .map(|info| info.window)
        })
        .collect()
}

#[test]
fn every_window_keeps_its_own_replies() {
    let atoms = atoms();
    let mut transport = FakeTransport::new(atoms.clone());
    let clients = vec![100_u32, 101, 102];
    for (index, client) in clients.iter().enumerate() {
        transport.normal_window(*client, index as u32 + 1, "Firefox");
        transport
            .sizes
            .insert(*client, (100 + index as u16 * 10, 600));
        transport
            .positions
            .insert(*client, (index as i16 * 100 + 100, 20));
    }
    let mut atom_names = HashMap::new();
    let collected = collect(
        &mut transport,
        &plan(clients.clone(), &atoms),
        &mut atom_names,
    )
    .expect("tick");
    let infos: Vec<WindowInfo> = clients
        .iter()
        .map(|client| {
            info(
                &collected,
                WindowId::new(u64::from(*client)),
                WorkspaceId::new(1),
                &atoms,
            )
            .expect("inventory")
            .expect("managed window")
        })
        .collect();
    assert_eq!(infos.len(), 3);
    assert_eq!(infos[0].membership, WorkspaceId::new(1).into());
    assert_eq!(infos[1].membership, WorkspaceId::new(2).into());
    assert_eq!(infos[2].membership, WorkspaceId::new(3).into());
    assert_eq!(infos[0].frame.x(), 99);
    assert_eq!(infos[1].frame.x(), 199);
    assert_eq!(infos[2].frame.x(), 299);
    assert_eq!(infos[0].frame.width(), 103);
    assert_eq!(infos[0].client.width(), 100);
    assert_eq!(infos[0].client.x(), 100);
}

#[test]
fn a_window_on_all_desktops_is_a_member_of_every_workspace() {
    let atoms = atoms();
    let mut transport = FakeTransport::new(atoms.clone());
    transport.normal_window(100, u32::MAX, "Firefox");
    let mut atom_names = HashMap::new();
    let collected =
        collect(&mut transport, &plan(vec![100], &atoms), &mut atom_names).expect("tick");
    let info = info(&collected, WindowId::new(100), WorkspaceId::new(1), &atoms)
        .expect("inventory")
        .expect("managed window");
    assert_eq!(
        info.membership,
        tessera_core::observed::WindowMembership::All
    );
    assert!(info.state.sticky.is_known_true());
}

type WindowBreak = fn(&mut FakeTransport, &Atoms, &mut HashMap<Atom, String>, &mut ReadCache);

/// Each row breaks windows; the survivors that must stay follow the row.
#[test]
fn a_dropped_window_costs_only_itself() {
    let rows: [(&str, WindowBreak, Vec<WindowId>); 5] = [
        (
            "a_window_that_vanished_is_dropped_and_the_others_survive",
            |t, _, _, _| {
                t.gone.insert(100);
            },
            vec![WindowId::new(101), WindowId::new(102)],
        ),
        (
            "a_window_whose_frame_extents_fails_with_bad_window_is_dropped_and_others_survive",
            |t, a, _, _| {
                t.bad_properties.insert((100, a.net_frame_extents));
            },
            vec![WindowId::new(101), WindowId::new(102)],
        ),
        (
            "a_window_gone_in_the_geometry_read_is_dropped",
            |t, _, _, _| {
                t.gone_frames.insert(100);
            },
            vec![WindowId::new(101), WindowId::new(102)],
        ),
        (
            "a_window_whose_state_read_fails_with_bad_window_is_dropped_and_others_survive",
            |t, a, names, cache| {
                // The warm tick caches both windows. The event forces one
                // re-read of window 100's desktop; that read is the state read.
                let _ = cached_tick(t, cache, names, &[100, 101], Instant::now());
                cache.observe(&property_event(100, a.net_wm_desktop));
                t.bad_properties.insert((100, a.net_wm_desktop));
            },
            vec![WindowId::new(101), WindowId::new(102)],
        ),
        (
            "a_malformed_property_drops_only_that_window",
            |t, a, _, _| {
                t.properties.insert((100, a.net_wm_desktop), cardinals(&[]));
                t.properties.insert(
                    (101, a.net_wm_window_type),
                    Property {
                        type_: 4,
                        format: 16,
                        bytes: vec![0; 2],
                    },
                );
            },
            vec![WindowId::new(102)],
        ),
    ];
    for (name, break_read, expected) in rows {
        let atoms = atoms();
        let mut transport = FakeTransport::new(atoms.clone());
        transport.normal_window(100, 0, "Firefox");
        transport.normal_window(101, 0, "Firefox");
        transport.normal_window(102, 0, "Firefox");
        let mut names = HashMap::new();
        let mut cache = ReadCache::default();
        break_read(&mut transport, &atoms, &mut names, &mut cache);
        let collected = cached_tick(
            &mut transport,
            &mut cache,
            &mut names,
            &[100, 101, 102],
            Instant::now(),
        );
        let survivors = managed_ids(&collected, &[100, 101, 102], 1, &atoms);
        assert_eq!(survivors, expected, "{name}");
    }
}

#[test]
fn the_window_manager_panel_is_listed_but_never_managed() {
    let atoms = atoms();
    let mut transport = FakeTransport::new(atoms.clone());
    transport.normal_window(100, 0, ewmh::XFCE_PANEL_CLASS);
    let mut atom_names = HashMap::new();
    let collected =
        collect(&mut transport, &plan(vec![100], &atoms), &mut atom_names).expect("tick");
    let info = info(&collected, WindowId::new(100), WorkspaceId::new(1), &atoms)
        .expect("inventory")
        .expect("the panel is listed");
    assert_eq!(info.window, WindowId::new(100));
    let types = ewmh::read_window_types(&collected.windows, 100, &atoms).expect("types");
    let state = ewmh::read_window_state(&collected.windows, 100, &atoms, Some(1)).expect("state");
    assert!(
        ewmh::unmanaged_reason_for(&types, &state, false, true).is_some(),
        "the panel must not be tiled"
    );
}

#[test]
fn a_dialog_is_listed_but_never_tiled() {
    let atoms = atoms();
    let mut transport = FakeTransport::new(atoms.clone());
    transport.normal_window(100, 0, "Firefox");
    transport
        .properties
        .insert((100, atoms.net_wm_window_type), cardinals(&[DIALOG]));
    let mut atom_names = HashMap::new();
    let collected =
        collect(&mut transport, &plan(vec![100], &atoms), &mut atom_names).expect("tick");
    let info = info(&collected, WindowId::new(100), WorkspaceId::new(1), &atoms)
        .expect("inventory")
        .expect("a dialog is listed");
    assert_eq!(info.window, WindowId::new(100));
    let types = ewmh::read_window_types(&collected.windows, 100, &atoms).expect("types");
    let state = ewmh::read_window_state(&collected.windows, 100, &atoms, Some(1)).expect("state");
    assert!(
        ewmh::unmanaged_reason_for(&types, &state, false, false).is_some(),
        "a dialog must not be tiled"
    );
}

#[test]
fn a_modal_window_is_listed_and_holds_the_input() {
    let atoms = atoms();
    let mut transport = FakeTransport::new(atoms.clone());
    transport.normal_window(100, 0, "Firefox");
    transport.properties.insert(
        (100, atoms.net_wm_state),
        cardinals(&[atoms.net_wm_state_modal]),
    );
    let mut atom_names = HashMap::new();
    let collected =
        collect(&mut transport, &plan(vec![100], &atoms), &mut atom_names).expect("tick");
    let id = WindowId::new(100);
    let active = WorkspaceId::new(1);
    match crate::session::inventory::read_client(
        &collected.windows,
        &collected.metadata,
        id,
        active,
        &[],
        &atoms,
    )
    .expect("inventory")
    {
        ClientRead::HoldsInput(listed) => assert_eq!(listed.window, id),
        ClientRead::Listed(_) => panic!("a modal window must hold the input, not merely list"),
        ClientRead::Skipped => panic!("a modal window must be listed"),
    }
    assert!(
        info(&collected, id, active, &atoms)
            .expect("inventory")
            .is_some(),
        "a modal window is listed"
    );
}

/// Each row breaks one read with a protocol error; the whole inventory must fail.
type Break = fn(&mut FakeTransport, &Atoms);

#[test]
fn a_protocol_error_in_a_read_propagates() {
    let rows: [(&str, Break); 5] = [
        ("a_protocol_error_in_the_frame_read_propagates", |t, a| {
            t.broken_properties.insert((100, a.net_frame_extents));
        }),
        (
            "a_protocol_error_in_the_geometry_read_propagates",
            |t, _| {
                t.broken_frames.insert(100);
            },
        ),
        (
            "a_protocol_error_in_the_position_read_propagates",
            |t, _| {
                t.broken_positions.insert(100);
            },
        ),
        ("a_protocol_error_in_the_state_read_propagates", |t, a| {
            t.broken_properties.insert((100, a.net_wm_state));
        }),
        ("a_protocol_error_in_the_type_read_propagates", |t, a| {
            t.broken_properties.insert((100, a.net_wm_window_type));
        }),
    ];
    for (name, break_read) in rows {
        let atoms = atoms();
        let mut transport = FakeTransport::new(atoms.clone());
        transport.normal_window(100, 0, "Firefox");
        break_read(&mut transport, &atoms);
        let mut atom_names = HashMap::new();
        let collected =
            collect(&mut transport, &plan(vec![100], &atoms), &mut atom_names).expect("tick");
        let result = info(&collected, WindowId::new(100), WorkspaceId::new(1), &atoms);
        assert!(
            matches!(result, Err(BackendError::Protocol { .. })),
            "{name}: {result:?}"
        );
    }
}
