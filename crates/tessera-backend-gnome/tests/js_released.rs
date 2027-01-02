// SPDX-License-Identifier: GPL-3.0-or-later
//! The extension of every released version against this build: `tests/js/released.mjs` runs the
//! released files under `node`, and its frames are decoded with the daemon's own types. An update of
//! Tessera leaves the extension of the user in place, so it must keep tiling with it.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;

use tessera_backend_bridge::{OperationReply, WireRect};
use tessera_backend_gnome::integrity::SHIPPED_EXTENSION_FILES;
use tessera_backend_gnome::protocol::{
    ACCEPTED_PROTOCOL_VERSIONS, GnomeEvent, GnomeResponse, PROTOCOL_VERSION,
};
use tessera_backend_test_support::add_unknown_fields;

/// The protocol of every release so far.
const RELEASED: u32 = 8;

/// The files of a released extension in `dir`. The releases from alpha.1 to alpha.4 and beta.1 are
/// equal; those from alpha.5 to alpha.7 are equal and differ from beta.1 by the files of their folder.
fn install(release: &str, dir: &Path) {
    let released = crate::support::manifest_dir().join("tests/released");
    for file in SHIPPED_EXTENSION_FILES {
        let own = released.join(release).join(file.name);
        let source = if own.exists() {
            own
        } else {
            released.join("1.0.0-beta.1").join(file.name)
        };
        std::fs::copy(source, dir.join(file.name)).expect("a released file");
    }
}

#[test]
fn the_extension_of_alpha_7_still_speaks_with_this_build() {
    speaks_with_this_build("1.0.0-alpha.7");
}

#[test]
fn the_extension_of_beta_1_still_speaks_with_this_build() {
    speaks_with_this_build("1.0.0-beta.1");
}

/// An extension of a later release may say more: what this build does not know is ignored.
#[test]
fn a_field_of_a_later_release_is_ignored() {
    for frame in frames("1.0.0-beta.1") {
        if frame["type"] == "handshake_ack" {
            continue;
        }
        let mut later = frame.clone();
        add_unknown_fields(&mut later);
        assert_eq!(decode(later), decode(frame));
    }
}

/// A frame of the extension, read as an answer or as an event.
fn decode(frame: serde_json::Value) -> Result<GnomeResponse, GnomeEvent> {
    serde_json::from_value(frame.clone()).map_err(|error| {
        serde_json::from_value(frame.clone())
            .unwrap_or_else(|_| panic!("this build cannot read {frame}: {error}"))
    })
}

/// What the extension of `release` writes in `tests/js/released.mjs`.
fn frames(release: &str) -> Vec<serde_json::Value> {
    let dir = tempfile::tempdir().expect("a directory for the released extension");
    install(release, dir.path());
    let output = Command::new("node")
        .arg(crate::support::manifest_dir().join("tests/js/released.mjs"))
        .arg(dir.path().join("extension.js"))
        .arg(PROTOCOL_VERSION.to_string())
        .env("TESSERA_PROTOCOL_VERSION", RELEASED.to_string())
        .output()
        .expect("node is required to run tests/js/released.mjs");
    assert!(
        output.status.success(),
        "released.mjs failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("released.mjs prints the frames")
}

fn speaks_with_this_build(release: &str) {
    let mut responses = Vec::new();
    let mut events = 0;
    for frame in frames(release) {
        match decode(frame) {
            Ok(response) => responses.push(response),
            Err(_event) => events += 1,
        }
    }

    let [refusal, acknowledged, answers @ ..] = responses.as_slice() else {
        panic!("a refusal and a session: {responses:?}");
    };
    let GnomeResponse::Refused {
        protocol_version: Some(spoken),
        ..
    } = refusal
    else {
        panic!("the released extension names its version: {refusal:?}");
    };
    assert_eq!(*spoken, RELEASED);
    assert!(ACCEPTED_PROTOCOL_VERSIONS.contains(spoken));
    let GnomeResponse::HandshakeAck(ack) = acknowledged else {
        panic!("a session in its own version: {acknowledged:?}");
    };
    for operation in ["window_enumerate", "window_move", "window_resize"] {
        assert!(
            ack.supported_operations
                .iter()
                .any(|name| name == operation),
            "{operation} is announced"
        );
    }
    assert!(
        !answers
            .iter()
            .any(|answer| matches!(answer, GnomeResponse::Refused { .. })),
        "{answers:?}"
    );
    let page = answers
        .iter()
        .find_map(|answer| match answer {
            GnomeResponse::SnapshotPage(page) => Some(page),
            _ => None,
        })
        .expect("a snapshot page");
    assert_eq!(page.windows.len(), 1);
    assert!(!page.outputs.is_empty());
    assert!(
        answers.contains(&GnomeResponse::OperationOutcome(OperationReply::Applied {
            operation_id: 1,
            observed_frame: Some(WireRect::new(10, 20, 300, 200)),
            signal_monotonic_us: None,
        })),
        "the window goes where it is told: {answers:?}"
    );
    assert!(
        answers
            .iter()
            .any(|answer| matches!(answer, GnomeResponse::IndicatorPublished(published) if published.seq == 1)),
        "the panel menu is drawn, with a field the release does not know: {answers:?}"
    );
    assert!(events > 0, "a moved window is announced");
}
