// SPDX-License-Identifier: GPL-3.0-or-later
//! The live transport against a real X server.

use super::*;

/// A transport that counts the round trips of the transport it wraps.
struct CountingTransport<'a> {
    inner: X11Transport<'a>,
    round_trips: usize,
    requests: usize,
    pending: usize,
}

impl Transport for CountingTransport<'_> {
    fn send(&mut self, request: Request) -> Result<(), BackendError> {
        self.requests += 1;
        self.pending += 1;
        self.inner.send(request)
    }

    fn resolve(&mut self) -> Vec<Reply> {
        if self.pending > 0 {
            self.round_trips += 1;
            self.pending = 0;
        }
        self.inner.resolve()
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_live_tick_costs_a_constant_number_of_round_trips() {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{CreateWindowAux, PropMode, WindowClass};
    use x11rb::wrapper::ConnectionExt as _;

    let Some((connection, screen_num)) =
        crate::common::connect_or_unrun("a_live_tick_costs_a_constant_number_of_round_trips")
    else {
        return;
    };
    let screen = &connection.setup().roots[screen_num];
    let root = screen.root;
    let atoms = Atoms::intern(&connection).expect("atoms");
    let normal = connection
        .intern_atom(false, b"_NET_WM_WINDOW_TYPE_NORMAL")
        .expect("atom")
        .reply()
        .expect("atom reply")
        .atom;
    let mut clients = Vec::new();
    for index in 0..10_u16 {
        let window = connection.generate_id().expect("window id");
        connection
            .create_window(
                x11rb::COPY_DEPTH_FROM_PARENT,
                window,
                root,
                i16::try_from(index).expect("small index") * 10,
                0,
                100,
                100,
                0,
                WindowClass::INPUT_OUTPUT,
                x11rb::COPY_FROM_PARENT,
                &CreateWindowAux::new(),
            )
            .expect("create window");
        connection
            .change_property32(
                PropMode::REPLACE,
                window,
                atoms.net_wm_window_type,
                x11rb::protocol::xproto::AtomEnum::ATOM,
                &[normal],
            )
            .expect("window type");
        connection
            .change_property8(
                PropMode::REPLACE,
                window,
                atoms.wm_class,
                x11rb::protocol::xproto::AtomEnum::STRING,
                b"instance\0Firefox\0",
            )
            .expect("window class");
        connection.map_window(window).expect("map window");
        clients.push(window);
    }
    let listed: Vec<u32> = clients.to_vec();
    connection
        .change_property32(
            PropMode::REPLACE,
            root,
            atoms.net_client_list,
            x11rb::protocol::xproto::AtomEnum::WINDOW,
            &listed,
        )
        .expect("client list");
    connection.flush().expect("flush");

    let mut transport = CountingTransport {
        inner: X11Transport::new(&connection),
        round_trips: 0,
        requests: 0,
        pending: 0,
    };
    let mut atom_names = HashMap::new();
    let plan = Plan {
        root,
        atoms: &atoms,
        clients: clients.clone(),
    };
    let collected = collect(&mut transport, &plan, &mut atom_names).expect("tick");
    assert_eq!(collected.windows.len(), clients.len());
    println!(
        "live tick: {} windows, {} requests, {} round trips",
        clients.len(),
        transport.requests,
        transport.round_trips
    );
    let full_tick = transport.round_trips;

    transport.round_trips = 0;
    transport.requests = 0;
    let one = Plan {
        root,
        atoms: &atoms,
        clients: clients[..1].to_vec(),
    };
    collect(&mut transport, &one, &mut HashMap::new()).expect("single window tick");
    assert_eq!(
        transport.round_trips,
        full_tick,
        "a tick of {} windows must cost the round trips of a tick of one",
        clients.len()
    );

    transport.round_trips = 0;
    transport.requests = 0;
    collect(&mut transport, &plan, &mut atom_names).expect("second tick");
    assert!(
        transport.round_trips < full_tick,
        "the cached atom names must cost a round trip less than the first tick"
    );
}
