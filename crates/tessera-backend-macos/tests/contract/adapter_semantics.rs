// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::outputs::*;
use tessera_backend::facets::{OutputGeometry, OutputId};
use tessera_backend_macos::client::output_id_of;
use tessera_backend_test_support::contract::{
    ContractFixture, NativeFacts, chord, inspection_violations, no_display_violations,
    window_state_violations,
};
use tessera_core::WorkspaceId;

fn trusted_session_with_window() -> (Arc<MockAxClient>, MacOsAxSession<MockAxClient>) {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    client.add_window(make_test_window(
        WindowId::new(7),
        Rect::new(10, 10, 400, 300).expect("rect"),
        true,
        true,
    ));
    let session = MacOsAxSession::new(Arc::clone(&client));
    (client, session)
}

#[test]
fn a_zoomed_window_is_not_fullscreen_and_stays_tileable() {
    // `AXFullScreen` is the only fullscreen the adapter reads; a zoomed window leaves it false.
    let (_client, session) = trusted_session_with_window();
    let found = window_state_violations(&session, WindowId::new(7));
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn the_inspection_groups_exactly_the_listed_windows() {
    let (_client, session) = trusted_session_with_window();
    let fixture = ContractFixture {
        window: WindowId::new(7),
        gone_window: WindowId::new(999_999),
        unknown_workspace: WorkspaceId::new(99),
        unknown_output: OutputId::from_stable_key("no such output"),
        occupied_chord: chord("t", true, true),
        refused_window: None,
        pick_timeout: None,
        native: NativeFacts::UNREAD,
    };
    let found = inspection_violations(session.inspection().expect("inspection"), &fixture);
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn a_session_without_a_display_fails_instead_of_inventing_a_screen() {
    let (client, _) = trusted_session_with_window();
    client.set_displays(Vec::new());
    let session = MacOsAxSession::new(client);
    let found = no_display_violations(&session, session.inspection());
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn a_rotation_that_cannot_be_read_is_an_error_and_stays_unknown_in_the_space() {
    // macOS has a source (`CGDisplayRotation`), so an odd angle is a malformed read, not
    // `Unsupported`; either way it is never `Normal`.
    let mut tall = display("tall", Rect::new(0, 0, 1080, 1920).unwrap(), true, None);
    tall.rotation = Err(tessera_backend_macos::error::DisplayReadError::MalformedRotation(45.0));
    let id = tall.output_id;
    let client = Arc::new(MockAxClient::default());
    client.set_displays(vec![tall]);
    let session = MacOsAxSession::new(client);
    assert!(session.rotation(id).is_err());
    let space = session.coordinate_space(id).expect("space").expect("some");
    assert_eq!(space.rotation(), None);
}

#[test]
fn a_display_name_is_used_when_uuid_is_unavailable() {
    assert_eq!(
        output_id_of(None, Some("Color LCD")),
        Ok(OutputId::from_stable_key("Color LCD"))
    );
}

#[test]
fn a_display_without_uuid_or_name_has_unknown_identity() {
    assert!(matches!(
        output_id_of(None, None),
        Err(tessera_backend_macos::error::DisplayReadError::IdentityUnknown)
    ));
}
