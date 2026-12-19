// SPDX-License-Identifier: GPL-3.0-or-later
//! The per-window read cache: what an event forgets, and the safety refresh.

use super::*;

use super::super::collect::property_plan;
use std::time::Duration;
use x11rb::protocol::xproto::{
    DestroyNotifyEvent, GravityNotifyEvent, MapNotifyEvent, ReparentNotifyEvent, UnmapNotifyEvent,
};

fn map_event(window: Window) -> Event {
    Event::MapNotify(MapNotifyEvent {
        response_type: 19,
        sequence: 0,
        event: window,
        window,
        override_redirect: false,
    })
}

fn unmap_event(window: Window) -> Event {
    Event::UnmapNotify(UnmapNotifyEvent {
        response_type: 18,
        sequence: 0,
        event: window,
        window,
        from_configure: false,
    })
}

fn gravity_event(window: Window) -> Event {
    Event::GravityNotify(GravityNotifyEvent {
        response_type: 24,
        sequence: 0,
        event: window,
        window,
        x: 0,
        y: 0,
    })
}

fn reparent_event(window: Window, parent: Window) -> Event {
    Event::ReparentNotify(ReparentNotifyEvent {
        response_type: 21,
        sequence: 0,
        event: window,
        window,
        parent,
        x: 0,
        y: 0,
        override_redirect: false,
    })
}

fn destroy_event(window: Window) -> Event {
    Event::DestroyNotify(DestroyNotifyEvent {
        response_type: 17,
        sequence: 0,
        event: window,
        window,
    })
}

/// What the application would see: the inventory entry and the metadata
/// of every client, in client order.
type View = Vec<(u32, Option<WindowInfo>, Option<WindowMetadata>)>;

fn view(collected: &Collected, clients: &[Window], atoms: &Atoms) -> View {
    clients
        .iter()
        .map(|client| {
            let id = WindowId::new(u64::from(*client));
            let info = window_info(
                &collected.windows,
                &collected.metadata,
                id,
                WorkspaceId::new(1),
                &[],
                atoms,
            )
            .expect("inventory");
            (*client, info, collected.metadata.get(&id).cloned())
        })
        .collect()
}

/// The full read of the state the transport holds now: the reference.
fn reference(transport: &mut FakeTransport, clients: &[Window]) -> View {
    let atoms = transport.atoms.clone();
    let collected = collect(
        transport,
        &plan(clients.to_vec(), &atoms),
        &mut HashMap::new(),
    )
    .expect("full read");
    view(&collected, clients, &atoms)
}

#[test]
fn a_steady_tick_asks_the_server_nothing_whatever_the_number_of_windows() {
    let mut steady = Vec::new();
    for count in [0_usize, 1, 8, 20] {
        let (mut transport, clients, _) = world(count);
        let mut cache = ReadCache::default();
        let mut names = HashMap::new();
        let now = Instant::now();
        cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
        let sent = transport.requests.len();
        let trips = transport.round_trips;
        cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
        steady.push((
            transport.requests.len() - sent,
            transport.round_trips - trips,
        ));
    }
    assert_eq!(
        steady,
        vec![(0, 0); 4],
        "an idle tick must send no request, with 0, 1, 8 or 20 windows"
    );
}

#[test]
fn the_first_tick_of_a_cache_is_the_full_read() {
    let (mut full, clients, atoms) = world(3);
    let (mut cached, _, _) = world(3);
    collect(
        &mut full,
        &plan(clients.clone(), &atoms),
        &mut HashMap::new(),
    )
    .expect("full");
    cached_tick(
        &mut cached,
        &mut ReadCache::default(),
        &mut HashMap::new(),
        &clients,
        Instant::now(),
    );
    assert_eq!(cached.requests, full.requests);
}

/// The request that reads `property` of `window`.
fn read_of(window: Window, property: Atom) -> Request {
    Request::Property { window, property }
}

#[test]
fn a_property_event_reads_that_property_again_and_nothing_else() {
    let (mut transport, clients, atoms) = world(3);
    let watched = property_plan(&atoms);
    let mut cache = ReadCache::default();
    let mut names = HashMap::new();
    let now = Instant::now();
    cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    for property in watched {
        cache.observe(&property_event(101, property));
        let sent = transport.requests.len();
        cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
        assert_eq!(
            transport.requests[sent..],
            [read_of(101, property)],
            "a change of property {property} must cost exactly one read"
        );
    }
    // A property the session never reads costs nothing.
    cache.observe(&property_event(101, 4242));
    let sent = transport.requests.len();
    cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    assert_eq!(transport.requests.len(), sent);
}

#[test]
fn a_retitle_is_seen_once_its_event_arrives() {
    let (mut transport, clients, atoms) = world(2);
    let mut cache = ReadCache::default();
    let mut names = HashMap::new();
    let now = Instant::now();
    cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    transport
        .properties
        .insert((101, atoms.net_wm_name), text("a new title"));
    cache.observe(&property_event(101, atoms.net_wm_name));
    let collected = cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    let title = &collected.metadata[&WindowId::new(101)].title;
    assert_eq!(title, "a new title");
    assert_eq!(
        view(&collected, &clients, &atoms),
        reference(&mut transport, &clients)
    );
}

#[test]
fn a_class_change_is_seen_once_its_event_arrives() {
    let (mut transport, clients, atoms) = world(2);
    let mut cache = ReadCache::default();
    let mut names = HashMap::new();
    let now = Instant::now();
    cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    transport
        .properties
        .insert((100, atoms.wm_class), text("other\0Xterm\0"));
    cache.observe(&property_event(100, atoms.wm_class));
    let collected = cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    assert_eq!(collected.metadata[&WindowId::new(100)].class, "Xterm");
}

#[test]
fn a_configure_event_reads_the_size_and_position_again() {
    let (mut transport, clients, _) = world(3);
    // The frame of each client is its own window, as xfwm4 makes it.
    for client in &clients {
        transport.parents.insert(*client, 1000 + *client);
    }
    let mut cache = ReadCache::default();
    let mut names = HashMap::new();
    let now = Instant::now();
    cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    // The client itself, and the frame that holds it.
    for window in [101, 1101] {
        cache.observe(&configure_event(window));
        let sent = transport.requests.len();
        cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
        assert_eq!(
            transport.requests[sent..],
            [
                Request::Geometry { window: 101 },
                Request::Translate {
                    window: 101,
                    root: ROOT
                }
            ],
            "a ConfigureNotify for window {window} must read client 101 again"
        );
    }
}

#[test]
fn map_unmap_and_gravity_events_read_the_size_and_position_again() {
    let (mut transport, clients, _) = world(2);
    let mut cache = ReadCache::default();
    let mut names = HashMap::new();
    let now = Instant::now();
    cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    for event in [map_event(100), unmap_event(100), gravity_event(100)] {
        cache.observe(&event);
        let sent = transport.requests.len();
        cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
        assert_eq!(
            transport.requests[sent..],
            [
                Request::Geometry { window: 100 },
                Request::Translate {
                    window: 100,
                    root: ROOT
                }
            ],
            "{event:?}"
        );
    }
}

#[test]
fn a_reparent_event_reads_the_frame_the_size_and_the_position_again() {
    let (mut transport, clients, _) = world(2);
    let mut cache = ReadCache::default();
    let mut names = HashMap::new();
    let now = Instant::now();
    cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    transport.parents.insert(100, 2000);
    cache.observe(&reparent_event(100, 2000));
    let sent = transport.requests.len();
    let collected = cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    assert_eq!(
        transport.requests[sent..],
        [
            Request::Tree { window: 100 },
            Request::Geometry { window: 100 },
            Request::Translate {
                window: 100,
                root: ROOT
            }
        ]
    );
    assert_eq!(collected.parents[&100], 2000);
}

#[test]
fn a_destroyed_window_is_read_in_full_when_its_id_is_reused() {
    let (mut transport, clients, atoms) = world(2);
    let mut cache = ReadCache::default();
    let mut names = HashMap::new();
    let now = Instant::now();
    cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    // The id 100 now belongs to another window, with other contents.
    transport
        .properties
        .insert((100, atoms.wm_class), text("other\0Reused\0"));
    cache.observe(&destroy_event(100));
    let sent = transport.requests.len();
    let collected = cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    assert_eq!(collected.metadata[&WindowId::new(100)].class, "Reused");
    assert_eq!(
        transport.requests[sent..]
            .iter()
            .filter(|request| matches!(request, Request::Mask { window: 100 }))
            .count(),
        1,
        "the new window must be subscribed to again"
    );
}

#[test]
fn a_window_that_leaves_the_client_list_is_forgotten() {
    let (mut transport, clients, atoms) = world(2);
    let mut cache = ReadCache::default();
    let mut names = HashMap::new();
    let now = Instant::now();
    cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    cached_tick(&mut transport, &mut cache, &mut names, &clients[..1], now);
    assert_eq!(cache.len(), clients[..1].len());
    // It comes back changed, with no event to announce it.
    transport
        .properties
        .insert((101, atoms.net_wm_name), text("back again"));
    let collected = cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    assert_eq!(collected.metadata[&WindowId::new(101)].title, "back again");
}

#[test]
fn an_event_for_an_unknown_window_changes_nothing() {
    let (mut transport, clients, atoms) = world(2);
    let mut cache = ReadCache::default();
    let mut names = HashMap::new();
    let now = Instant::now();
    cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    for event in [
        property_event(999, atoms.net_wm_name),
        configure_event(999),
        reparent_event(999, 1),
        destroy_event(999),
    ] {
        cache.observe(&event);
    }
    assert_eq!(cache.len(), clients.len());
    let sent = transport.requests.len();
    cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    assert_eq!(transport.requests.len(), sent);
}

#[test]
fn the_safety_refresh_reads_every_client_again_once_per_interval() {
    let (mut transport, clients, atoms) = world(3);
    let mut cache = ReadCache::with_refresh(Duration::from_secs(1));
    let mut names = HashMap::new();
    let t0 = Instant::now();
    cached_tick(&mut transport, &mut cache, &mut names, &clients, t0);
    // A change that no event announced: a lost event.
    transport
        .properties
        .insert((100, atoms.net_wm_name), text("unannounced"));
    let sent = transport.requests.len();
    let before = cached_tick(
        &mut transport,
        &mut cache,
        &mut names,
        &clients,
        t0 + Duration::from_millis(999),
    );
    assert_eq!(transport.requests.len(), sent, "still within the interval");
    assert_eq!(before.metadata[&WindowId::new(100)].title, "window");

    let after = cached_tick(
        &mut transport,
        &mut cache,
        &mut names,
        &clients,
        t0 + Duration::from_secs(1),
    );
    assert_eq!(after.metadata[&WindowId::new(100)].title, "unannounced");
    assert_eq!(
        view(&after, &clients, &atoms),
        reference(&mut transport, &clients)
    );
    // The refresh is the full read of the first tick, but for the atom names
    // the session already holds.
    let is_name = |request: &&Request| matches!(request, Request::AtomName { .. });
    let first_read: Vec<_> = transport.requests[..sent]
        .iter()
        .filter(|request| !is_name(request))
        .collect();
    let refresh: Vec<_> = transport.requests[sent..sent + first_read.len()]
        .iter()
        .collect();
    assert_eq!(refresh, first_read);
    // And the interval starts again from it.
    let sent = transport.requests.len();
    cached_tick(
        &mut transport,
        &mut cache,
        &mut names,
        &clients,
        t0 + Duration::from_millis(1999),
    );
    assert_eq!(transport.requests.len(), sent);
}

#[test]
fn a_failed_read_is_not_cached() {
    let (mut transport, clients, atoms) = world(2);
    let mut cache = ReadCache::default();
    let mut names = HashMap::new();
    let now = Instant::now();
    // The window vanished mid-read: every request about it fails.
    transport.gone.insert(100);
    let collected = cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    assert!(
        window_info(
            &collected.windows,
            &collected.metadata,
            WindowId::new(100),
            WorkspaceId::new(1),
            &[],
            &atoms,
        )
        .expect("inventory")
        .is_none(),
        "the vanished window is dropped, the tick survives"
    );
    assert!(collected.metadata.contains_key(&WindowId::new(101)));
    // It is back: the next tick asks again instead of answering with the
    // failure.
    transport.gone.clear();
    let collected = cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    assert_eq!(
        view(&collected, &clients, &atoms),
        reference(&mut transport, &clients)
    );
    assert!(view(&collected, &clients, &atoms)[0].1.is_some());
}

#[test]
fn a_failed_tick_leaves_nothing_in_the_cache() {
    let (mut transport, clients, atoms) = world(2);
    let mut cache = ReadCache::default();
    let mut names = HashMap::new();
    let now = Instant::now();
    cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    assert_eq!(cache.len(), clients.len());
    // The connection breaks while the tick still has something to read.
    cache.observe(&property_event(100, atoms.net_wm_name));
    transport.refuse = true;
    let failed = collect_cached(
        &mut transport,
        &plan(clients.clone(), &atoms),
        &mut names,
        &mut cache,
        now,
    );
    assert!(failed.is_err());
    assert!(cache.is_empty(), "a read nobody can vouch for is dropped");
    transport.refuse = false;
    let collected = cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    assert_eq!(
        view(&collected, &clients, &atoms),
        reference(&mut transport, &clients)
    );
}

/// One scripted change of the server, with the events it sends.
struct Step {
    name: &'static str,
    events: Vec<Event>,
}

#[test]
fn the_cached_read_equals_the_full_read_after_every_change() {
    let (mut transport, mut clients, atoms) = world(3);
    for client in &clients {
        transport.parents.insert(*client, 1000 + *client);
    }
    let mut cache = ReadCache::with_refresh(Duration::from_secs(3600));
    let mut names = HashMap::new();
    let now = Instant::now();
    let first = cached_tick(&mut transport, &mut cache, &mut names, &clients, now);
    assert_eq!(
        view(&first, &clients, &atoms),
        reference(&mut transport, &clients)
    );

    // Each change is made on the server, then its events are delivered.
    let mut apply = |transport: &mut FakeTransport, clients: &[Window], step: Step| {
        for event in &step.events {
            cache.observe(event);
        }
        let cached = cached_tick(transport, &mut cache, &mut names, clients, now);
        assert_eq!(
            view(&cached, clients, &atoms),
            reference(transport, clients),
            "the cached read differs from the full read after: {}",
            step.name
        );
    };

    // A new window maps: it enters the client list.
    transport.normal_window(110, 2, "Gimp");
    transport.parents.insert(110, 1110);
    clients.push(110);
    apply(
        &mut transport,
        &clients,
        Step {
            name: "map",
            events: vec![map_event(110), reparent_event(110, 1110)],
        },
    );

    // A window moves.
    transport.positions.insert(100, (300, 40));
    apply(
        &mut transport,
        &clients,
        Step {
            name: "move",
            events: vec![configure_event(1100), configure_event(100)],
        },
    );

    // A window is resized, and the server reports new extents with it.
    transport.sizes.insert(101, (640, 480));
    transport
        .properties
        .insert((101, atoms.net_frame_extents), cardinals(&[2, 3, 4, 5]));
    apply(
        &mut transport,
        &clients,
        Step {
            name: "resize",
            events: vec![
                configure_event(1101),
                configure_event(101),
                property_event(101, atoms.net_frame_extents),
            ],
        },
    );

    // A window is retitled and changes class.
    transport
        .properties
        .insert((102, atoms.net_wm_name), text("retitled"));
    apply(
        &mut transport,
        &clients,
        Step {
            name: "retitle",
            events: vec![property_event(102, atoms.net_wm_name)],
        },
    );
    transport
        .properties
        .insert((102, atoms.wm_class), text("instance\0Emacs\0"));
    apply(
        &mut transport,
        &clients,
        Step {
            name: "class",
            events: vec![property_event(102, atoms.wm_class)],
        },
    );

    // A window changes workspace.
    transport
        .properties
        .insert((100, atoms.net_wm_desktop), cardinals(&[3]));
    apply(
        &mut transport,
        &clients,
        Step {
            name: "workspace",
            events: vec![property_event(100, atoms.net_wm_desktop)],
        },
    );

    // A window goes fullscreen and takes the screen.
    transport.properties.insert(
        (101, atoms.net_wm_state),
        cardinals(&[atoms.net_wm_state_fullscreen]),
    );
    transport.sizes.insert(101, (1920, 1080));
    transport.positions.insert(101, (0, 0));
    apply(
        &mut transport,
        &clients,
        Step {
            name: "fullscreen",
            events: vec![
                property_event(101, atoms.net_wm_state),
                configure_event(1101),
                configure_event(101),
            ],
        },
    );

    // A window unmaps for good: it leaves the client list.
    clients.retain(|client| *client != 110);
    apply(
        &mut transport,
        &clients,
        Step {
            name: "unmap",
            events: vec![unmap_event(110)],
        },
    );

    // A window is destroyed.
    clients.retain(|client| *client != 100);
    transport.gone.insert(100);
    apply(
        &mut transport,
        &clients,
        Step {
            name: "destroy",
            events: vec![destroy_event(100)],
        },
    );
}
