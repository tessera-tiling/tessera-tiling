// SPDX-License-Identifier: GPL-3.0-or-later
//! Every command id of the core action table belongs to a Shortcuts group
//! by an explicit entry, never by a substring of the id.

use tessera_core::actions::action_ids;
use tessera_ui::preferences::sections::{ShortcutSubject, command_ids};

#[test]
fn every_core_action_id_has_an_explicit_shortcut_subject() {
    let ids = action_ids();
    assert!(!ids.is_empty());
    for id in &ids {
        assert!(
            ShortcutSubject::of_command(id).is_some(),
            "action id `{id}` has no subject in the core table"
        );
    }
    for id in command_ids() {
        assert!(ShortcutSubject::of_command(&id).is_some(), "{id}");
    }
}

#[test]
fn a_new_id_gets_no_subject_by_resemblance() {
    for id in [
        "layout-new",
        "new-screen-thing",
        "throw-space",
        "reevaluate-all",
    ] {
        assert_eq!(ShortcutSubject::of_command(id), None, "{id}");
    }
}

#[test]
fn the_groups_keep_their_assignment() {
    use ShortcutSubject::*;
    for (id, subject) in [
        ("focus-screen-3", Monitors),
        ("throw-screen-2", Monitors),
        ("throw-space-7", Areas),
        ("command2", Windows),
    ] {
        assert_eq!(ShortcutSubject::of_command(id), Some(subject), "{id}");
    }
    for &(id, subject) in ShortcutSubject::fixed_subjects() {
        assert_eq!(ShortcutSubject::of_command(id), Some(subject), "{id}");
    }
}
