// SPDX-License-Identifier: GPL-3.0-or-later
//! The core hands out workspace ids for the keys an adapter reports.

use tessera_core::WorkspaceId;
use tessera_core::workspace::WorkspaceRegistry;

#[test]
fn a_key_keeps_the_id_it_was_given() {
    let mut registry = WorkspaceRegistry::starting_at(WorkspaceId::FIRST);
    let first = registry.id_for("desktop-a");
    let second = registry.id_for("desktop-b");
    assert_eq!(first, WorkspaceId::FIRST);
    assert_ne!(first, second);
    assert_eq!(registry.id_for("desktop-a"), first);
}

#[test]
fn a_forgotten_key_never_gets_its_id_back_or_gives_it_away() {
    let mut registry = WorkspaceRegistry::starting_at(WorkspaceId::FIRST);
    let a = registry.id_for("a");
    let b = registry.id_for("b");
    registry.retain(|key, _| *key == "b");
    assert_eq!(registry.live(), vec![b]);
    let reopened = registry.id_for("a");
    assert_ne!(reopened, a);
    assert_ne!(reopened, b);
}

#[test]
fn live_ids_ascend_and_the_registry_starts_empty() {
    let mut registry = WorkspaceRegistry::starting_at(WorkspaceId::SINGLE);
    assert!(registry.live().is_empty());
    let ids = [
        registry.id_for(3_u8),
        registry.id_for(1),
        registry.id_for(2),
    ];
    assert_eq!(registry.live(), ids.to_vec());
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
}
