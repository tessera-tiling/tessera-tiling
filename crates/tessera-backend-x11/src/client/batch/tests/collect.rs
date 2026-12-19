// SPDX-License-Identifier: GPL-3.0-or-later
//! The requests of a tick and the round trips they cost.

use super::*;

#[test]
fn a_tick_costs_the_same_round_trips_for_any_number_of_windows() {
    let atoms = atoms();
    let mut costs = Vec::new();
    for count in [1_usize, 5, 20] {
        let mut transport = FakeTransport::new(atoms.clone());
        let clients: Vec<Window> = (0..count as u32).map(|index| 100 + index).collect();
        for (index, client) in clients.iter().enumerate() {
            transport.normal_window(*client, index as u32 % 4, "Firefox");
        }
        let mut atom_names = HashMap::new();
        let collected = collect(
            &mut transport,
            &plan(clients.clone(), &atoms),
            &mut atom_names,
        )
        .expect("tick");
        assert_eq!(collected.windows.len(), count);
        costs.push(transport.round_trips);
    }
    assert!(
        costs.windows(2).all(|pair| pair[0] == pair[1]),
        "the round trips of a tick must not grow with the number of windows: {costs:?}"
    );
}

#[test]
fn a_steady_tick_reuses_the_atom_names_of_the_session() {
    let atoms = atoms();
    let mut transport = FakeTransport::new(atoms.clone());
    let clients = vec![100_u32, 101];
    for (index, client) in clients.iter().enumerate() {
        transport.normal_window(*client, index as u32, "Firefox");
    }
    let mut atom_names = HashMap::new();
    collect(
        &mut transport,
        &plan(clients.clone(), &atoms),
        &mut atom_names,
    )
    .expect("first tick");
    let first_tick = transport.round_trips;
    let sent = transport.requests.len();
    transport.round_trips = 0;
    collect(&mut transport, &plan(clients, &atoms), &mut atom_names).expect("second tick");
    assert!(
        transport.round_trips < first_tick,
        "the cached atom names must cost a round trip less than the first tick"
    );
    assert!(
        !transport.requests[sent..]
            .iter()
            .any(|request| matches!(request, Request::AtomName { .. })),
        "the cached atom names must not be asked for again"
    );
}

/// A fake that remembers how many requests had been sent each time a round
/// trip read its replies.
struct ResolveLog {
    inner: FakeTransport,
    resolved_at: Vec<usize>,
}

impl Transport for ResolveLog {
    fn send(&mut self, request: Request) -> Result<(), BackendError> {
        self.inner.send(request)
    }

    fn resolve(&mut self) -> Vec<Reply> {
        let replies = self.inner.resolve();
        if !replies.is_empty() {
            self.resolved_at.push(self.inner.requests.len());
        }
        replies
    }
}

#[test]
fn sends_all_requests_before_resolving() {
    let atoms = atoms();
    let mut inner = FakeTransport::new(atoms.clone());
    let clients = vec![100_u32, 101, 102];
    for client in &clients {
        inner.normal_window(*client, 0, "Firefox");
    }
    let mut transport = ResolveLog {
        inner,
        resolved_at: Vec::new(),
    };
    collect(
        &mut transport,
        &plan(clients.clone(), &atoms),
        &mut HashMap::new(),
    )
    .expect("tick");
    let requests = &transport.inner.requests;
    let trees = requests
        .iter()
        .filter(|request| matches!(request, Request::Tree { .. }))
        .count();
    assert_eq!(
        transport.resolved_at[0], trees,
        "every tree query is sent before the first reply is read"
    );
    let per_window =
        |request: &Request| !matches!(request, Request::Tree { .. } | Request::AtomName { .. });
    let first = requests.iter().position(per_window).expect("reads");
    let last = requests.iter().rposition(per_window).expect("reads");
    assert!(
        transport
            .resolved_at
            .iter()
            .all(|sent| !(first < *sent && *sent <= last)),
        "no reply is read while the reads of the windows are still being sent: {:?}",
        transport.resolved_at
    );
}

#[test]
fn a_refused_event_mask_is_reported_and_asked_again() {
    let (mut transport, clients, atoms) = world(2);
    transport.refused_masks.insert(clients[0]);
    let mut cache = ReadCache::default();
    let mut names = HashMap::new();
    let first = collect_cached(
        &mut transport,
        &plan(clients.clone(), &atoms),
        &mut names,
        &mut cache,
        Instant::now(),
    )
    .expect("tick");
    assert_eq!(
        first.mask_failures.len(),
        transport.refused_masks.len(),
        "the refusal must be reported"
    );
    assert!(
        !cache.is_masked(clients[0]),
        "a refused mask is not a subscription"
    );
    assert!(cache.is_masked(clients[1]));

    transport.refused_masks.clear();
    transport.requests.clear();
    let second = collect_cached(
        &mut transport,
        &plan(clients.clone(), &atoms),
        &mut names,
        &mut cache,
        Instant::now(),
    )
    .expect("tick");
    assert!(second.mask_failures.is_empty());
    assert!(cache.is_masked(clients[0]));
    assert_eq!(
        transport
            .requests
            .iter()
            .filter(|request| matches!(request, Request::Mask { .. }))
            .count(),
        1,
        "only the refused client is asked again"
    );
}

/// Everything read before the server accepted the mask is a read the session
/// would never hear change: a client whose mask was refused must not keep any
/// of that tick's answers, or the first tick after the acceptance would serve
/// them as current and a change in between would go unannounced.
#[test]
fn a_refused_event_mask_keeps_nothing_the_tick_read() {
    let (mut transport, clients, atoms) = world(1);
    transport.refused_masks.insert(clients[0]);
    let mut cache = ReadCache::default();
    let mut names = HashMap::new();
    let first = collect_cached(
        &mut transport,
        &plan(clients.clone(), &atoms),
        &mut names,
        &mut cache,
        Instant::now(),
    )
    .expect("tick");
    assert_eq!(
        first.windows.windows[&clients[0]].geometry,
        Some(Ok((800, 600))),
        "control: the refused tick still answers from what it read"
    );
    assert!(
        cache.replies(clients[0]).is_none_or(|replies| {
            replies.properties.is_empty()
                && replies.geometry.is_none()
                && replies.translate.is_none()
        }),
        "a refused mask is not a subscription: nothing that tick read may be cached"
    );

    // The window is resized before the server accepts the mask.
    transport.sizes.insert(clients[0], (1, 1));
    transport.positions.insert(clients[0], (7, 9));
    transport.refused_masks.clear();
    let second = collect_cached(
        &mut transport,
        &plan(clients.clone(), &atoms),
        &mut names,
        &mut cache,
        Instant::now(),
    )
    .expect("tick");
    let window = &second.windows.windows[&clients[0]];
    assert_eq!(
        window.geometry,
        Some(Ok((1, 1))),
        "the new size is observed"
    );
    assert_eq!(
        window.translate,
        Some(Ok((7, 9))),
        "the new position is observed"
    );
    assert!(cache.is_masked(clients[0]));
}

#[test]
fn a_vanished_window_is_not_a_mask_failure() {
    let (mut transport, clients, atoms) = world(1);
    transport.gone.insert(clients[0]);
    let mut cache = ReadCache::default();
    let collected = collect_cached(
        &mut transport,
        &plan(clients.clone(), &atoms),
        &mut HashMap::new(),
        &mut cache,
        Instant::now(),
    )
    .expect("tick");
    assert!(collected.mask_failures.is_empty());
    assert!(!cache.is_masked(clients[0]));
}
