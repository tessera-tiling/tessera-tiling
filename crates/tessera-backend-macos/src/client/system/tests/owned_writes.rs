// SPDX-License-Identifier: GPL-3.0-or-later
//! Which writes pass in a client that owns only the app instances a test launched. The processes,
//! bundle ids, scans and the permission are made up: nothing here reaches another process.

use std::collections::HashMap;
use std::sync::Arc;

use objc2_application_services::AXUIElement;
use tessera_backend::WindowId;

use super::super::{Element, SystemAxClient};
use crate::client::{AxAttribute, AxClient};
use crate::error::{AxError, lock};

const CLIENT: &str = "app.example.client";
const LAUNCHED: u32 = 4242;
const RELAUNCHED: u32 = 4300;

/// Two elements are equal when they were made for the same process.
fn element(pid: u32) -> Element {
    // SAFETY: the token only names a process; making it sends nothing and the process need not
    // exist.
    Element(unsafe { AXUIElement::new_application(pid as i32) })
}

fn owner(moves: bool) -> SystemAxClient {
    SystemAxClient::default().with_owned_apps(HashMap::from([(LAUNCHED, CLIENT.to_owned())]), moves)
}

/// One scan that read a single window. A later scan reads the same window again, so its id stays
/// whatever process, bundle id or element it has now.
fn scan(client: &SystemAxClient, pid: u32, bundle_id: &str, element: &Element) -> WindowId {
    let fresh = vec![(pid, bundle_id.to_owned(), element.clone())];
    let mut tracked = lock(&client.registry);
    tracked.begin_enumeration();
    let (ids, _) = tracked.seed_scan(fresh, |_, _| true);
    let entry = tracked.get(ids[0]).expect("a scanned window").clone();
    if let Some(owned) = &client.owned {
        owned.register(&[entry]);
    }
    ids[0]
}

/// The answer for a write of `attr` while the process has the Accessibility permission.
fn trusted(client: &SystemAxClient, id: WindowId, attr: AxAttribute) -> Result<(), AxError> {
    client.writable(id, attr, || true).map(|_| ())
}

#[test]
fn owned_window_write_is_allowed_for_launched_pid_with_matching_bundle() {
    let client = owner(false);
    let window = element(LAUNCHED);
    let id = scan(&client, LAUNCHED, CLIENT, &window);
    let target = client
        .writable(id, AxAttribute::Size, || true)
        .expect("a launched window may be resized");
    assert!(Element(target) == window);
}

#[test]
fn same_bundle_foreign_pid_window_write_is_refused() {
    let client = owner(true);
    let id = scan(&client, 9999, CLIENT, &element(9999));
    for attr in [AxAttribute::Size, AxAttribute::Position] {
        assert_eq!(
            trusted(&client, id, attr),
            Err(AxError::ActionUnsupported),
            "{attr:?}"
        );
    }
    assert_eq!(
        client.set_size(id, 800, 600),
        Err(AxError::ActionUnsupported)
    );
}

#[test]
fn relaunched_client_new_pid_window_write_is_refused() {
    let client = owner(false);
    let id = scan(&client, RELAUNCHED, CLIENT, &element(RELAUNCHED));
    assert_eq!(
        trusted(&client, id, AxAttribute::Size),
        Err(AxError::ActionUnsupported)
    );
}

#[test]
fn write_gate_is_rechecked_per_call_after_relaunch() {
    let client = owner(false);
    let window = element(LAUNCHED);
    let id = scan(&client, LAUNCHED, CLIENT, &window);
    assert_eq!(trusted(&client, id, AxAttribute::Size), Ok(()));
    assert_eq!(scan(&client, RELAUNCHED, CLIENT, &window), id);
    assert_eq!(
        trusted(&client, id, AxAttribute::Size),
        Err(AxError::ActionUnsupported)
    );
}

#[test]
fn bundle_mismatch_for_launched_pid_is_refused() {
    let client = owner(false);
    let id = scan(&client, LAUNCHED, "app.example.other", &element(LAUNCHED));
    assert_eq!(
        trusted(&client, id, AxAttribute::Size),
        Err(AxError::ActionUnsupported)
    );
}

#[test]
fn unregistered_window_write_is_refused() {
    let client = owner(false);
    let unknown = WindowId::new(99);
    assert_eq!(
        client.set_size(unknown, 800, 600),
        Err(AxError::InvalidUiElement)
    );
    // Known to the registry, but no scan of the launched instances read it.
    let id = lock(&client.registry).seen(LAUNCHED, CLIENT, element(LAUNCHED), |a, b| a == b);
    assert_eq!(
        client.set_size(id, 800, 600),
        Err(AxError::ActionUnsupported)
    );
}

#[test]
fn replaced_registry_element_is_refused() {
    let client = owner(false);
    let id = scan(&client, LAUNCHED, CLIENT, &element(LAUNCHED));
    assert_eq!(scan(&client, LAUNCHED, CLIENT, &element(7)), id);
    assert_eq!(
        trusted(&client, id, AxAttribute::Size),
        Err(AxError::ActionUnsupported)
    );
}

#[test]
fn untrusted_owned_write_is_refused() {
    let client = owner(false);
    let id = scan(&client, LAUNCHED, CLIENT, &element(LAUNCHED));
    let answer = client.writable(id, AxAttribute::Size, || false);
    assert_eq!(answer.map(|_| ()), Err(AxError::ApiDisabled));
}

#[test]
fn owned_client_refuses_every_write_but_size_and_an_allowed_position() {
    let refused = Err(AxError::ActionUnsupported);
    let client = owner(false);
    let id = scan(&client, LAUNCHED, CLIENT, &element(LAUNCHED));
    assert_eq!(client.set_position(id, 0, 0), refused);
    assert_eq!(client.set_focused(id, true), refused);
    assert_eq!(client.set_minimized(id, true), refused);
    assert_eq!(client.set_fullscreen(id, true), refused);
    assert_eq!(client.set_enhanced_user_interface(id, false), refused);
    assert_eq!(client.begin_pick(Arc::new(|_| {})), refused);

    let client = owner(true);
    let id = scan(&client, LAUNCHED, CLIENT, &element(LAUNCHED));
    assert_eq!(trusted(&client, id, AxAttribute::Position), Ok(()));
    assert_eq!(client.set_minimized(id, true), refused);
}

#[test]
fn shipped_mode_write_rule_is_unchanged() {
    let client = SystemAxClient::default();
    let id = scan(&client, 9999, CLIENT, &element(9999));
    for attr in [
        AxAttribute::Size,
        AxAttribute::Position,
        AxAttribute::Focused,
        AxAttribute::Minimized,
        AxAttribute::Fullscreen,
    ] {
        assert_eq!(trusted(&client, id, attr), Ok(()), "{attr:?}");
    }
    assert_eq!(client.write_rule(|| true), Ok(()));
    assert_eq!(client.write_rule(|| false), Err(AxError::ApiDisabled));
    let unknown = WindowId::new(99);
    assert_eq!(
        trusted(&client, unknown, AxAttribute::Size),
        Err(AxError::InvalidUiElement)
    );
    // Without the permission the window is not even looked up.
    let untrusted = client.writable(unknown, AxAttribute::Size, || false);
    assert_eq!(untrusted.map(|_| ()), Err(AxError::ApiDisabled));
}
