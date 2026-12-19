// SPDX-License-Identifier: GPL-3.0-or-later
//! An untrusted read drops the observed inventory, so a re-grant never serves a pre-revocation list.

use std::sync::Arc;

use tessera_backend::WindowId;
use tessera_backend::registry::SessionDriver;
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_backend_macos::MacOsAxSession;
use tessera_backend_macos::client::AxWindowSnapshot;
use tessera_backend_macos::mock::{MockAxClient, ax_window};
use tessera_core::geometry::Rect;
use tessera_core::rules::WindowRuleSet;

fn window(id: u64) -> AxWindowSnapshot {
    AxWindowSnapshot {
        pid: Some(42),
        executable: "Example".to_owned(),
        app_name: "Example App".to_owned(),
        title: format!("Document {id}"),
        frame: Rect::new(0, 0, 1200, 900).expect("frame"),
        ..ax_window(id)
    }
}

#[test]
fn untrusted_read_invalidates_the_observed_inventory() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1));
    client.add_window(window(2));
    let session = MacOsAxSession::new(client.clone());
    session.snapshot().expect("initial inventory");

    client.set_trusted(false);
    session
        .snapshot()
        .expect("untrusted snapshot is displays alone");
    client.remove_window(WindowId::new(1));
    client.set_trusted(true);

    let windows = session
        .inspection()
        .expect("inspection")
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &WindowRuleSet::default(),
        )
        .expect("new grant");
    let ids: Vec<_> = windows.iter().map(|w| w.id).collect();
    assert!(
        !ids.contains(&1),
        "destroyed window served from the pre-revocation cache: {ids:?}"
    );
}
#[test]
fn revoked_then_granted_during_one_tick_does_not_emit_inventory_loss() {
    use tessera_backend::BackendEvent;

    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    client.add_window(window(1));
    client.add_window(window(2));
    let session = MacOsAxSession::new(client.clone());
    // The first poll tick publishes the seeded inventory; the second stable tick
    // must be quiet.
    let _ = session.tick().expect("seeding tick");
    let stable = session.tick().expect("stable trusted tick");
    assert!(
        stable.events.iter().all(|event| !matches!(
            event,
            BackendEvent::WindowAppeared(_) | BackendEvent::WindowDisappeared(_)
        )),
        "stable tick churned: {:?}",
        stable.events
    );

    // Trust flips between the tick's first probe and its snapshot read: one tick
    // must judge the list and the diff by the same reading, so the granted
    // reading the tick started with still lists both windows.
    client.set_trust_reads([true, false]);
    let flipped = session.tick().expect("mid-flip tick");
    let flipped_snapshot = flipped.snapshot.as_ref().expect("mid-flip snapshot");
    assert!(
        flipped_snapshot.window(WindowId::new(1)).is_some()
            && flipped_snapshot.window(WindowId::new(2)).is_some(),
        "mid-tick flip emptied the snapshot: {:?}",
        flipped_snapshot.windows
    );

    // The next stable read still contains the windows: no drop followed by
    // mass reappearance.
    let next = session.tick().expect("next stable tick");
    assert!(
        !next.events.iter().any(|e| matches!(
            e,
            BackendEvent::WindowAppeared(_) | BackendEvent::WindowDisappeared(_)
        )),
        "stable read after the flip churned: {:?}",
        next.events
    );
    let snapshot = next.snapshot.as_ref().expect("stable snapshot");
    assert!(
        snapshot.window(WindowId::new(1)).is_some() && snapshot.window(WindowId::new(2)).is_some(),
        "stable read lost windows: {:?}",
        snapshot.windows
    );
}
