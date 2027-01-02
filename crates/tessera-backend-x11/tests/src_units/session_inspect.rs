// SPDX-License-Identifier: GPL-3.0-or-later
//! The inspection dump through the same scripted X server: a client that
//! vanishes while its properties are read costs the dump that client only.

use crate::scripted_x::*;
use tessera_backend_x11::xfwm4::debug::inspect_windows_with_rules;
use tessera_core::rules::WindowRuleSet;

/// `ewmh::read_property` answers a destroyed window with `WindowGone`, and the
/// dump skips such a client as it skips any other that vanished, instead of
/// failing for every client it lists.
#[test]
fn a_client_destroyed_while_the_dump_reads_it_is_skipped() {
    let (gone, kept) = (0x0060_000b_u32, 0x0060_000c_u32);
    let mut script = Script::default();
    // Listed by the window manager, destroyed before the dump reads it.
    script_desktops(&mut script, &[gone, kept]);
    script.gone.insert(gone);
    let (session, _server, thread) = session(script);

    let windows = inspect_windows_with_rules(
        &session.connection,
        ROOT,
        true,
        true,
        &WindowRuleSet::default(),
    )
    .expect("a vanished client is not a dump failure");

    let ids: Vec<u64> = windows.iter().map(|window| window.id).collect();
    assert_eq!(ids, vec![u64::from(kept)]);
    drop(session);
    thread.join().expect("the scripted server");
}

/// A client the server refuses to read is not a client that vanished: the
/// dump reports the refusal instead of listing the client as absent.
#[test]
fn a_client_the_server_refuses_to_read_fails_the_dump() {
    let refused = 0x0060_000e_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[refused]);
    // The client is there, but the server refuses to read its properties.
    script.refused.insert(refused);
    let (session, _server, thread) = session(script);

    let error = inspect_windows_with_rules(
        &session.connection,
        ROOT,
        true,
        true,
        &WindowRuleSet::default(),
    )
    .expect_err("a refused read is not a vanished client");
    assert!(
        matches!(error, tessera_backend::BackendError::Protocol { .. }),
        "{error:?}"
    );
    drop(session);
    thread.join().expect("the scripted server");
}

#[test]
fn the_debug_listing_matches_title_rules_before_redacting() {
    use tessera_core::rules::{WindowPlacementClass, WindowRule};

    let (matching, other) = (0x0060_0010, 0x0060_0011);
    let mut script = Script::default();
    script_desktops(&mut script, &[matching, other]);
    for (window, title) in [(matching, *b"Draft   "), (other, *b"Final   ")] {
        script.frames.insert(window, [0, 0, 800, 600]);
        let words = |bytes: [u8; 8]| {
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .copied()
                .map(u32::from_le_bytes)
                .collect()
        };
        script
            .properties
            .insert((window, "WM_CLASS".to_owned()), words(*b"app\0app\0"));
        script
            .properties
            .insert((window, "_NET_WM_NAME".to_owned()), words(title));
    }
    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles("app", vec!["Draft*"])],
        ..WindowRuleSet::default()
    };
    let (session, _server, thread) = session(script);
    let windows = inspect_windows_with_rules(&session.connection, ROOT, true, true, &rules)
        .expect("debug window listing");
    drop(session);
    thread.join().expect("the scripted server");

    let report: Vec<_> = windows
        .iter()
        .map(|window| (window.id, window.placement, window.title.as_str()))
        .collect();
    assert_eq!(
        report,
        [
            (
                u64::from(matching),
                WindowPlacementClass::Floating,
                tessera_backend::REDACTED_TITLE
            ),
            (
                u64::from(other),
                WindowPlacementClass::Tiled,
                tessera_backend::REDACTED_TITLE
            ),
        ]
    );
}
