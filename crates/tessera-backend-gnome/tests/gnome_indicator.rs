// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The panel indicator through the GNOME extension, against a fake extension on a real unix
//! socket: the facet exists only when the extension announces it, a publication is applied only
//! once the extension confirmed it, refusals and silence are typed errors, an activation reaches
//! the sink it was registered with, and the extension's documented reply and event decode to their typed forms.

use crate::support;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use support::MockPeerVerifier;
use tessera_backend::registry::{BackendFactory, SessionDriver};
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::connector::{ConnectorState, GnomeConnector};
use tessera_backend_gnome::doubles::fake_shell::Dir;
use tessera_backend_gnome::doubles::indicator_shell::IndicatorShell;
use tessera_backend_gnome::indicator::{GnomeIndicatorChannel, IndicatorChannelError};
use tessera_backend_gnome::protocol::{
    GnomeEvent, GnomeResponse, REASON_INDICATOR_MALFORMED, extension_policy,
};

const UID: u32 = 1000;
const VERIFIER: MockPeerVerifier = MockPeerVerifier { reported_uid: UID };
const SETTLE: Duration = Duration::from_secs(10);

fn indicator_limit(name: &str) -> usize {
    extension_policy()["indicator"][name]
        .as_u64()
        .expect("indicator policy limit") as usize
}

fn session(dir: &Dir) -> (GnomeWaylandAdapter, Box<dyn SessionDriver>) {
    let adapter = GnomeWaylandAdapter::new();
    {
        let client = adapter.client();
        let mut client = client.lock().unwrap();
        let state = GnomeConnector::new(dir.socket(), UID).connect(&mut client, &VERIFIER);
        assert!(
            matches!(state, ConnectorState::Connected { .. }),
            "{state:?}"
        );
    }
    let probe = adapter.probe();
    assert!(probe.is_available(), "{probe:?}");
    let driver = adapter.open(&probe).unwrap();
    (adapter, driver)
}

fn link(adapter: &GnomeWaylandAdapter) -> GnomeIndicatorChannel {
    GnomeIndicatorChannel::new(adapter.client())
}

fn item(id: u32, kind: &str, label: &str) -> serde_json::Value {
    serde_json::json!({"id": id, "kind": kind, "label": label, "enabled": true})
}

fn publication(seq: u64) -> serde_json::Value {
    let image = vec![0x89; indicator_limit("image_bytes")];
    let mut tiled = item(2, "radio", "Grade");
    tiled["checked"] = true.into();
    tiled["shortcut"] = "Super+Alt+G".into();
    tiled["thumbnail_rgba"] = image.clone().into();
    let mut layouts = item(1, "submenu", "Layout");
    layouts["children"] = vec![tiled].into();
    serde_json::json!({
        "seq": seq,
        "button_name": "Tessera",
        "tooltip": "Tessera: Organização ativa",
        "icon_rgba": image,
        "organizing": false,
        "items": [layouts, item(3, "separator", ""), item(4, "action", "Sair")],
    })
}

fn bytes(payload: &serde_json::Value) -> Vec<u8> {
    serde_json::to_vec(payload).unwrap()
}

#[test]
fn an_extension_that_does_not_announce_the_indicator_has_none() {
    let dir = Dir::new("indicator-old");
    let _shell = IndicatorShell::start(&dir, false);
    let (adapter, driver) = session(&dir);
    let link = link(&adapter);
    assert!(!link.available());
    assert!(!driver.carries_surface_presses());
    let result = link.publish(&bytes(&publication(1)));
    assert!(
        matches!(result, Err(IndicatorChannelError::Unsupported)),
        "{result:?}"
    );
    link.remove()
        .expect("removing an unsupported indicator is already complete");
}

#[test]
fn a_publication_is_applied_once_the_extension_confirmed_it() {
    let dir = Dir::new("indicator-publish");
    let shell = IndicatorShell::start(&dir, true);
    let (adapter, _driver) = session(&dir);
    let link = link(&adapter);
    assert!(link.available());
    link.publish(&bytes(&publication(1))).unwrap();
    link.publish(&bytes(&publication(2))).unwrap();
    assert_eq!(
        shell.script.lock().unwrap().published,
        vec![publication(1), publication(2)]
    );
    link.remove().unwrap();
    assert_eq!(shell.script.lock().unwrap().removals, 1);
}

#[test]
fn a_refusal_and_silence_are_typed_errors() {
    let dir = Dir::new("indicator-refused");
    let shell = IndicatorShell::start(&dir, true);
    let (adapter, _driver) = session(&dir);
    let link = link(&adapter);
    shell.script.lock().unwrap().refuse = Some(REASON_INDICATOR_MALFORMED.to_owned());
    assert!(matches!(
        link.publish(&bytes(&publication(1))),
        Err(IndicatorChannelError::Refused(reason)) if reason == REASON_INDICATOR_MALFORMED
    ));
    shell.script.lock().unwrap().refuse = None;
    shell.script.lock().unwrap().silent = true;
    assert!(matches!(
        link.publish(&bytes(&publication(2))),
        Err(IndicatorChannelError::Unconfirmed)
    ));
}

#[test]
fn a_payload_without_a_numeric_seq_is_malformed_and_never_sent() {
    let dir = Dir::new("indicator-malformed");
    let shell = IndicatorShell::start(&dir, true);
    let (adapter, _driver) = session(&dir);
    let link = link(&adapter);
    for payload in [&b"not json"[..], br#"{"items":[]}"#] {
        assert!(matches!(
            link.publish(payload),
            Err(IndicatorChannelError::Malformed)
        ));
    }
    assert!(shell.script.lock().unwrap().published.is_empty());
}

#[test]
fn an_activation_reaches_the_sink_with_its_publication_and_entry() {
    let dir = Dir::new("indicator-activate");
    let shell = IndicatorShell::start(&dir, true);
    let (adapter, driver) = session(&dir);
    let link = link(&adapter);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    link.set_sink(Arc::new(move |publish_seq, id| {
        sink.lock().unwrap().push((publish_seq, id));
    }));
    link.publish(&bytes(&publication(5))).unwrap();
    assert!(driver.carries_surface_presses());
    shell.pick(5, 4);
    let deadline = Instant::now() + SETTLE;
    while seen.lock().unwrap().is_empty() && Instant::now() < deadline {
        support::tick::wait_for_pushed_event(
            &*driver,
            "the indicator activation",
            deadline.saturating_duration_since(Instant::now()),
        );
        driver.events().unwrap();
    }
    assert_eq!(*seen.lock().unwrap(), vec![(5, 4)]);
}

#[test]
fn an_extension_reply_and_event_of_the_documented_json_decode_to_their_typed_forms() {
    let answer: GnomeResponse = serde_json::from_str(
        r#"{"type":"indicator_published","payload":{"epoch":7,"operation_id":3,"seq":5}}"#,
    )
    .unwrap();
    assert!(matches!(answer, GnomeResponse::IndicatorPublished(a) if a.seq == 5));
    let event: GnomeEvent = serde_json::from_str(
        r#"{"event":"indicator_activated","payload":{"seq":2,"epoch":7,"publish_seq":5,"id":4}}"#,
    )
    .unwrap();
    assert_eq!(
        event,
        GnomeEvent::IndicatorActivated {
            seq: 2,
            epoch: 7,
            publish_seq: 5,
            id: 4,
        }
    );
}
