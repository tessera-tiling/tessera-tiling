// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

/// A lost extension is found again only if it greets within the limit of a dial.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shipped_extension_greets_within_the_limit_of_a_dial() {
    use std::os::unix::net::UnixStream;
    use std::time::Instant;
    use tessera_backend::timing::LINK_DIAL_LIMIT;
    use tessera_backend_gnome::transport::{DefaultPeerVerifier, UnixTransport};

    if !test_env::require_profile("wayland_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    gnome_live::admit_once();
    let mut client = GnomeIpcClient::observer();
    let begun = Instant::now();
    let stream = UnixStream::connect(socket()).expect("the extension listens");
    client
        .connect(
            UnixTransport::new(stream),
            &DefaultPeerVerifier,
            gnome_live::uid(),
        )
        .expect("the extension greets");
    let greeting = begun.elapsed();
    client.fetch_snapshot().expect("the extension answers");
    println!(
        "EVIDENCE gnome dial: greeting {greeting:?}, snapshot {:?}",
        begun.elapsed().saturating_sub(greeting)
    );
    assert!(greeting < LINK_DIAL_LIMIT, "{greeting:?}");
}

/// An observer reads the Shell next to the attached controller: it takes no slot and no token, and
/// both see the same window.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_observer_reads_the_shell_while_the_controller_is_attached() {
    if !test_env::require_profile("wayland_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let (mut controller, _epoch) = connect(&socket());
    let dir = tempfile::tempdir().unwrap();
    let _window = Client::spawn(&[], dir.path(), "tessera-observer-probe");
    let (mut observer, _epoch) = connect_observer(&socket());
    let seen = window_titled(&mut observer, "tessera-observer-probe");
    assert_eq!(
        window_titled(&mut controller, "tessera-observer-probe").window,
        seen.window,
        "controller and observer see the same window"
    );
}
