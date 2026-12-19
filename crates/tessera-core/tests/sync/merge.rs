// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeMap;

use tessera_core::sync::merge::{Conflict, Merged, Outcome, merge_maps, merge3};

/// (case, base, local, remote, outcome) for one key; `None` is an absent key.
#[allow(
    clippy::type_complexity,
    reason = "a table of optional values reads best inline"
)]
const CASES: &[(&str, Option<i32>, Option<i32>, Option<i32>, Outcome<i32>)] = &[
    (
        "nothing changed",
        Some(1),
        Some(1),
        Some(1),
        Outcome::KeepLocal,
    ),
    (
        "only remote changed",
        Some(1),
        Some(1),
        Some(2),
        Outcome::TakeRemote(Some(2)),
    ),
    (
        "only local changed",
        Some(1),
        Some(2),
        Some(1),
        Outcome::KeepLocal,
    ),
    (
        "both changed equally",
        Some(1),
        Some(2),
        Some(2),
        Outcome::KeepLocal,
    ),
    (
        "both changed differently",
        Some(1),
        Some(2),
        Some(3),
        Outcome::Conflict { remote: Some(3) },
    ),
    (
        "added remotely",
        None,
        None,
        Some(2),
        Outcome::TakeRemote(Some(2)),
    ),
    ("added locally", None, Some(2), None, Outcome::KeepLocal),
    (
        "added equally on both",
        None,
        Some(2),
        Some(2),
        Outcome::KeepLocal,
    ),
    (
        "added differently on both",
        None,
        Some(2),
        Some(3),
        Outcome::Conflict { remote: Some(3) },
    ),
    (
        "removed remotely, unchanged locally",
        Some(1),
        Some(1),
        None,
        Outcome::TakeRemote(None),
    ),
    (
        "removed locally, unchanged remotely",
        Some(1),
        None,
        Some(1),
        Outcome::KeepLocal,
    ),
    ("removed on both", Some(1), None, None, Outcome::KeepLocal),
    (
        "removed remotely, changed locally",
        Some(1),
        Some(2),
        None,
        Outcome::Conflict { remote: None },
    ),
    (
        "removed locally, changed remotely",
        Some(1),
        None,
        Some(2),
        Outcome::Conflict { remote: Some(2) },
    ),
];

#[test]
fn every_three_way_case() {
    for (case, base, local, remote, want) in CASES {
        assert_eq!(
            merge3(base.as_ref(), local.as_ref(), remote.as_ref()),
            *want,
            "{case}"
        );
    }
}

fn map(entries: &[(&str, i32)]) -> BTreeMap<String, i32> {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), *value))
        .collect()
}

#[test]
fn different_keys_edited_on_two_machines_both_apply() {
    let base = map(&[("layouts", 1), ("floating", 1)]);
    let local = map(&[("layouts", 2), ("floating", 1)]);
    let remote = map(&[("layouts", 1), ("floating", 2)]);
    assert_eq!(
        merge_maps(&base, &local, &remote),
        Merged {
            apply: BTreeMap::from([("floating".to_owned(), Some(2))]),
            conflicts: Vec::new(),
        }
    );
}

#[test]
fn same_key_edited_differently_keeps_local_and_records_remote() {
    let base = map(&[("window-margin-size", 4), ("theme", 1)]);
    let local = map(&[("window-margin-size", 8), ("theme", 1)]);
    let remote = map(&[("window-margin-size", 12), ("theme", 2)]);
    assert_eq!(
        merge_maps(&base, &local, &remote),
        Merged {
            apply: BTreeMap::from([("theme".to_owned(), Some(2))]),
            conflicts: vec![Conflict {
                key: "window-margin-size".to_owned(),
                local: Some(8),
                remote: Some(12),
            }],
        }
    );
}

#[test]
fn a_file_removed_remotely_and_unchanged_locally_is_removed() {
    let base = map(&[("layouts/a.js", 1), ("layouts/b.js", 1)]);
    let local = base.clone();
    let remote = map(&[("layouts/b.js", 1)]);
    assert_eq!(
        merge_maps(&base, &local, &remote).apply,
        BTreeMap::from([("layouts/a.js".to_owned(), None)])
    );
}

#[test]
fn a_file_removed_remotely_and_changed_locally_is_a_conflict() {
    let base = map(&[("layouts/a.js", 1)]);
    let local = map(&[("layouts/a.js", 2)]);
    let remote = BTreeMap::new();
    let merged = merge_maps(&base, &local, &remote);
    assert!(merged.apply.is_empty());
    assert_eq!(
        merged.conflicts,
        vec![Conflict {
            key: "layouts/a.js".to_owned(),
            local: Some(2),
            remote: None
        }]
    );
}
