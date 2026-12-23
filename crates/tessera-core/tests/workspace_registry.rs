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
fn a_restored_key_has_its_id_again_and_never_gives_it_away() {
    let mut registry = WorkspaceRegistry::starting_at(WorkspaceId::FIRST);
    registry.restore([("a", WorkspaceId::new(2))], WorkspaceId::new(5));
    let b = registry.id_for("b");
    assert_eq!(registry.id_for("a"), WorkspaceId::new(2));
    assert_eq!(b, WorkspaceId::new(5));
}

#[test]
fn ids_ascend_in_the_order_of_first_sight() {
    let mut registry = WorkspaceRegistry::starting_at(WorkspaceId::SINGLE);
    let ids = [3_u8, 1, 2].map(|key| registry.id_for(key));
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
}
