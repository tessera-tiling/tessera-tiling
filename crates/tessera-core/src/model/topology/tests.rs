// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn recapture_keeps_unseen_workspace_sizes_after_removal() {
    let [active, former, unseen, removed, moved] = [0, 1, 2, 3, 4].map(WorkspaceId::new);
    let dock = TopologyKey::from_outputs([OutputKey::new("dock")]);
    let laptop = TopologyKey::from_outputs([OutputKey::new("laptop")]);
    let mut store = TopologyProfileStore::default();
    let mut session = crate::Session::default();
    session.update_policy(|policy| policy.layout_memory = LayoutMemory::PerWorkspace);
    session.slot_mut(None).options.main_pane_ratio = 0.63;
    store.save(
        dock.clone(),
        TopologyProfile {
            workspace: Some(former),
            main_pane_ratio: Some(0.7),
            workspace_ratios: [(active, 0.4), (unseen, 0.55), (removed, 0.8), (moved, 0.58)]
                .into(),
            ..TopologyProfile::capture(&session, 5)
        },
    );
    assert!(store.renumber_workspaces(&[(moved, removed)].into()));
    store.on_outputs_changed(&dock, &laptop, TopologyProfile::capture(&session, 9));
    let saved = store.get(&dock).unwrap();
    assert_eq!(saved.workspace, Some(active));
    assert_eq!(saved.main_pane_ratio, Some(0.63));
    assert_eq!(
        saved.workspace_ratios,
        [(former, 0.7), (unseen, 0.55), (removed, 0.58)].into()
    );
}

#[test]
fn topology_key_normalizes_and_dedups_output_order() {
    let a = TopologyKey::from_outputs([
        OutputKey::new("DP-1"),
        OutputKey::new("eDP-1"),
        OutputKey::new("DP-1"),
    ]);
    let b = TopologyKey::from_outputs([OutputKey::new("eDP-1"), OutputKey::new("DP-1")]);
    assert_eq!(a, b);
    assert_eq!(a.as_storage_id(), "DP-1+eDP-1");
}

#[test]
fn a_set_is_found_by_the_other_names_of_its_monitors() {
    let of = |gap| TopologyProfile {
        workspace: None,
        layout_memory: LayoutMemory::Global,
        workspace_ratios: BTreeMap::new(),
        main_pane_ratio: Some(0.5),
        gap,
        scoped_output: None,
    };
    let set =
        |keys: &[&str]| TopologyKey::from_outputs(keys.iter().copied().map(OutputKey::new));
    let first = ["k-dp-1", "DP-1", "k"].map(str::to_owned);
    let second = ["k-dp-2", "DP-2", "k"].map(str::to_owned);
    let names: [&[String]; 2] = [&first, &second];
    let current = set(&["k-dp-1", "k-dp-2"]);
    let adopted = |stored: &[(&[&str], u32)]| {
        let mut store = TopologyProfileStore::default();
        for (keys, gap) in stored {
            store.save(set(keys), of(*gap));
        }
        store.adopt(&current, &names);
        assert!(
            stored
                .iter()
                .all(|(keys, _)| store.get(&set(keys)).is_some())
        );
        store.get(&current).map(|profile| profile.gap)
    };

    assert_eq!(adopted(&[(&["DP-1", "DP-2"], 3)]), Some(3));
    // The name of both can only be the second monitor here.
    assert_eq!(adopted(&[(&["DP-1", "k"], 4)]), Some(4));
    assert_eq!(
        adopted(&[(&["DP-1", "DP-2"], 3), (&["k-dp-1", "k-dp-2"], 5)]),
        Some(5)
    );
    for other in [
        &["DP-1"][..],
        &["DP-1", "k-dp-1"],
        &["DP-1", "DP-3"],
        &["DP-1", "DP-2", "DP-3"],
    ] {
        assert_eq!(adopted(&[(other, 6)]), None, "{other:?}");
    }
}

#[test]
fn on_outputs_changed_saves_previous_and_restores_matching_profile() {
    let mut store = TopologyProfileStore::default();
    let laptop = TopologyKey::from_outputs([OutputKey::new("eDP-1")]);
    let docked = TopologyKey::from_outputs([OutputKey::new("eDP-1"), OutputKey::new("DP-1")]);

    let laptop_profile = TopologyProfile {
        layout_memory: LayoutMemory::PerWorkspace,
        workspace: Some(WorkspaceId::new(1)),
        workspace_ratios: BTreeMap::new(),
        main_pane_ratio: Some(0.55),
        gap: 8,
        scoped_output: None,
    };
    let docked_profile = TopologyProfile {
        layout_memory: LayoutMemory::Global,
        workspace: None,
        workspace_ratios: BTreeMap::new(),
        main_pane_ratio: Some(0.65),
        gap: 16,
        scoped_output: None,
    };

    store.save(docked.clone(), docked_profile.clone());
    let restored = store.on_outputs_changed(&laptop, &docked, laptop_profile.clone());
    assert_eq!(restored, Some(docked_profile));
    assert_eq!(store.get(&laptop), Some(&laptop_profile));
}

#[test]
fn a_profile_follows_the_number_of_its_workspace_and_forgets_a_removed_one() {
    let key = TopologyKey::from_outputs([OutputKey::new("eDP-1")]);
    let on = |workspace| TopologyProfile {
        layout_memory: LayoutMemory::PerWorkspace,
        workspace: Some(WorkspaceId::new(workspace)),
        workspace_ratios: BTreeMap::new(),
        main_pane_ratio: Some(0.7),
        gap: 8,
        scoped_output: None,
    };
    // Workspace 0 was removed: 1 and 2 are 0 and 1 now.
    let moved =
        [(1, 0), (2, 1)].map(|(old, new)| (WorkspaceId::new(old), WorkspaceId::new(new)));
    for (old, new) in [(0, None), (1, Some(0)), (2, Some(1))] {
        let mut store = TopologyProfileStore::default();
        store.save(key.clone(), on(old));
        assert!(store.renumber_workspaces(&BTreeMap::from(moved)));
        let profile = store.get(&key).unwrap();
        assert_eq!(
            (profile.workspace, profile.main_pane_ratio),
            (new.map(WorkspaceId::new), new.map(|_| 0.7)),
            "workspace {old}"
        );
    }
    // A size saved without its workspace still waits for one.
    let mut store = TopologyProfileStore::default();
    let old = TopologyProfile {
        workspace: None,
        ..on(0)
    };
    store.save(key.clone(), old.clone());
    assert!(!store.renumber_workspaces(&BTreeMap::from(moved)));
    assert_eq!(store.get(&key), Some(&old));
}
