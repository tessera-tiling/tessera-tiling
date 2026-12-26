// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeMap;

use tessera_core::sync::merge::{Clock, Conflict, Entries, merge};

type Edits = &'static [(&'static str, u64)];

fn clock(edits: Edits) -> Clock {
    edits
        .iter()
        .map(|(machine, generation)| ((*machine).to_owned(), *generation))
        .collect()
}

fn entries(value: Option<i32>, edits: Edits) -> Entries<i32> {
    Entries {
        values: value
            .map(|value| ("hud".to_owned(), value))
            .into_iter()
            .collect(),
        edits: BTreeMap::from([("hud".to_owned(), clock(edits))]),
    }
}

enum Want {
    Keep,
    Take,
    Conflict,
}

/// (case, local value and edits, remote value and edits, outcome) for one key.
type Case = (
    &'static str,
    (Option<i32>, Edits),
    (Option<i32>, Edits),
    Want,
);

const CASES: &[Case] = &[
    ("never edited", (Some(1), &[]), (Some(1), &[]), Want::Keep),
    (
        "different and never edited since sync began",
        (Some(1), &[]),
        (Some(2), &[]),
        Want::Conflict,
    ),
    (
        "only remote edited",
        (Some(1), &[]),
        (Some(2), &[("b", 2)]),
        Want::Take,
    ),
    (
        "only local edited",
        (Some(2), &[("a", 2)]),
        (Some(1), &[]),
        Want::Keep,
    ),
    (
        "remote edited over the local edit",
        (Some(1), &[("a", 2)]),
        (Some(2), &[("a", 2), ("b", 3)]),
        Want::Take,
    ),
    (
        "local edited again, remote has the edit before",
        (Some(3), &[("a", 4)]),
        (Some(1), &[("a", 2)]),
        Want::Keep,
    ),
    (
        "both edited differently",
        (Some(1), &[("a", 2)]),
        (Some(2), &[("b", 2)]),
        Want::Conflict,
    ),
    (
        "both edited equally",
        (Some(1), &[("a", 2)]),
        (Some(1), &[("b", 2)]),
        Want::Keep,
    ),
    (
        "added remotely",
        (None, &[]),
        (Some(2), &[("b", 1)]),
        Want::Take,
    ),
    (
        "added locally",
        (Some(2), &[("a", 1)]),
        (None, &[]),
        Want::Keep,
    ),
    (
        "never edited here and not synced by the other machine",
        (Some(1), &[]),
        (None, &[]),
        Want::Keep,
    ),
    (
        "removed remotely",
        (Some(1), &[]),
        (None, &[("b", 2)]),
        Want::Take,
    ),
    (
        "removed locally",
        (None, &[("a", 2)]),
        (Some(1), &[]),
        Want::Keep,
    ),
    (
        "removed remotely, edited locally",
        (Some(2), &[("a", 2)]),
        (None, &[("b", 2)]),
        Want::Conflict,
    ),
    (
        "removed locally, edited remotely",
        (None, &[("a", 2)]),
        (Some(2), &[("b", 2)]),
        Want::Conflict,
    ),
    (
        "the same edits, written in another form on this machine",
        (Some(0), &[("b", 2)]),
        (None, &[("b", 2)]),
        Want::Keep,
    ),
];

#[test]
fn every_case_of_one_key() {
    for (case, (mine, my_edits), (theirs, their_edits), want) in CASES {
        let merged = merge(&entries(*mine, my_edits), &entries(*theirs, their_edits));
        let (apply, conflicts) = match want {
            Want::Keep => (BTreeMap::new(), Vec::new()),
            Want::Take => (BTreeMap::from([("hud".to_owned(), *theirs)]), Vec::new()),
            Want::Conflict => (
                BTreeMap::new(),
                vec![Conflict {
                    key: "hud".to_owned(),
                    local: *mine,
                    remote: *theirs,
                }],
            ),
        };
        assert_eq!(
            (merged.apply, merged.conflicts),
            (apply, conflicts),
            "{case}"
        );
    }
}

#[test]
fn a_taken_or_agreed_value_includes_the_edits_of_both_machines() {
    let both = BTreeMap::from([("hud".to_owned(), clock(&[("a", 2), ("b", 3)]))]);
    let local = entries(Some(1), &[("a", 2)]);

    let taken = merge(&local, &entries(Some(2), &[("a", 2), ("b", 3)]));
    let agreed = merge(&local, &entries(Some(1), &[("b", 3)]));
    let conflict = merge(&local, &entries(Some(2), &[("b", 3)]));

    assert_eq!(taken.edits, both);
    assert_eq!(agreed.edits, both);
    assert_eq!(taken.settled, vec!["hud".to_owned()]);
    assert_eq!(agreed.settled, vec!["hud".to_owned()]);
    assert_eq!(conflict.edits, local.edits, "a conflict stays one");
    assert_eq!(conflict.settled, Vec::<String>::new());
}

#[test]
fn only_a_first_meeting_prefers_an_unedited_non_default() {
    use tessera_core::sync::merge::merge_with_defaults;
    let defaults = BTreeMap::from([("hud".to_owned(), 8)]);
    let old = entries(Some(12), &[]);
    let fresh = entries(Some(8), &[]);
    let missing = entries(None, &[]);
    assert_eq!(merge(&fresh, &old).conflicts.len(), 1);
    for local in [&fresh, &missing] {
        let result = merge_with_defaults(local, &old, Some(&defaults), |_| false);
        assert_eq!(result.apply["hud"], Some(12));
        assert!(result.conflicts.is_empty());
        let reverse = merge_with_defaults(&old, local, Some(&defaults), |_| false);
        assert!(reverse.apply.is_empty() && reverse.conflicts.is_empty());
    }
    assert_eq!(
        merge_with_defaults(&old, &entries(Some(14), &[]), Some(&defaults), |_| false)
            .conflicts
            .len(),
        1
    );
}

/// Nobody knows whether the user changed an entry that cannot be read.
#[test]
fn a_change_of_an_unread_entry_is_a_conflict_and_replaces_nothing() {
    use tessera_core::sync::merge::merge_with_defaults;
    let defaults = BTreeMap::new();
    let edited = entries(Some(2), &[("b", 2)]);
    let removed = entries(None, &[("b", 2)]);
    let never_edited = entries(Some(2), &[]);
    for (local, remote) in [
        (entries(Some(1), &[]), &edited),
        (entries(Some(1), &[]), &removed),
        (entries(None, &[]), &edited),
        (entries(None, &[]), &never_edited),
    ] {
        let merged = merge_with_defaults(&local, remote, Some(&defaults), |key| key == "hud");
        assert_eq!(merged.apply, BTreeMap::new());
        assert_eq!(merged.conflicts.len(), 1, "{local:?} {remote:?}");
        assert_eq!(merged.edits, local.edits);
    }
    let same = merge_with_defaults(&entries(Some(2), &[]), &edited, None, |_| true);
    assert_eq!((same.apply, same.conflicts), (BTreeMap::new(), Vec::new()));
}
