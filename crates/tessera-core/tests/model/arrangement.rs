// SPDX-License-Identifier: GPL-3.0-or-later
use super::commands_support::{A, B};
fn state() -> tessera_core::model::Session {
    let mut s = super::commands_support::state();
    for w in s.windows.values_mut() {
        w.observed.frame = w.observed.client;
    }
    s
}
use tessera_core::{
    commands::{Command, apply_command},
    layout::{LayoutId, WindowId, bsp::BspTree},
    model::{WorkspaceId, arrangement::*},
    observed::Observed,
};

fn monitors() -> Monitors {
    Monitors::new([(A, "one", "panel", 0, 0), (B, "two", "dock", 1000, 0)])
}
#[test]
fn monitor_identity_ignores_port_and_order_and_counts_twins() {
    assert_eq!(
        monitors().key,
        Monitors::new([(B, "other", "dock", 0, 0), (A, "next", "panel", 1, 0)]).key
    );
    let twins = Monitors::new([(B, "a", "same", 1, 0), (A, "b", "same", 0, 0)]);
    assert_eq!(twins.outputs, vec![A, B]);
    assert_ne!(
        Monitors::new([(A, "a", "", 0, 0)]).key,
        Monitors::new([(A, "b", "", 0, 0)]).key
    );
}
#[test]
fn restore_rank_weights_splits_and_workspace_without_focus() {
    let mut s = state();
    let ws = s.workspace;
    let area = s.areas.entry((ws, A)).or_default();
    let ids = [3, 1, 2].map(WindowId::new);
    area.rank = ids.to_vec();
    area.weights.insert(LayoutId::DEFAULT, vec![1, 2, 3]);
    let mut tree = BspTree::new();
    for id in ids {
        tree.insert(id);
    }
    tree.set_split_ratio(0, 620);
    area.bsp = Some(tree);
    let saved = area.clone();
    let before = s.capture_arrangement(&monitors());
    s.areas.clear();
    s.move_window_to_workspace(ids[0], WorkspaceId::new(1))
        .unwrap();
    let plan = before.plan(&s, &monitors(), true);
    assert!(plan.moves.iter().any(|m| m.workspace == Some(ws)));
    apply_command(&mut s, Command::RestoreArrangement(Box::new(plan.clone()))).unwrap();
    let restored = &s.areas[&(ws, A)];
    assert_eq!(restored.rank, saved.rank);
    assert_eq!(restored.weights, saved.weights);
    assert_eq!(restored.bsp, saved.bsp);
    assert_eq!(s.workspace, ws);
    assert_eq!(s.active_window(), Some(ids[1]));
}
#[test]
fn minimized_maximized_and_missing_keep_their_rank_until_closed() {
    let mut s = state();
    let mut store = ArrangementStore::default();
    let m = monitors();
    let saved = s.capture_arrangement(&m);
    store.record(m.key.clone(), saved.clone());
    s.windows
        .get_mut(&WindowId::new(1))
        .unwrap()
        .observed
        .minimized = Observed::Known(true);
    s.windows
        .get_mut(&WindowId::new(2))
        .unwrap()
        .observed
        .maximized = Observed::Known(true);
    s.windows.remove(&WindowId::new(3));
    store.record(m.key.clone(), s.capture_arrangement(&m));
    assert_eq!(store.get(&m.key), Some(&saved));
    store.retain(|id| s.windows.contains_key(&id));
    assert_ne!(store.get(&m.key), Some(&saved));
    for i in 0..8 {
        store.record(
            Monitors::new([(A, "", &i.to_string()[..], 0, 0)]).key,
            saved.clone(),
        );
    }
    assert!(store.get(&m.key).is_none());
}

#[test]
fn frames_fit_smaller_screens_and_excluded_windows_need_a_first_frame() {
    let mut s = state();
    let id = WindowId::new(3);
    s.windows.get_mut(&id).unwrap().model.set_user_float(true);
    let saved = s.capture_arrangement(&monitors());
    s.set_work_area(
        A,
        tessera_core::geometry::Rect::new(50, 70, 400, 300).unwrap(),
    );
    s.update_policy(|p| p.scope = tessera_core::model::TilingScope::Output(B));
    assert!(
        !saved
            .plan(&s, &monitors(), true)
            .moves
            .iter()
            .any(|m| m.window == id)
    );
    s.record_first_frame(id);
    let plan = saved.plan(&s, &monitors(), true);
    assert_eq!(
        plan.moves.iter().find(|m| m.window == id).unwrap().frame,
        s.output_work_area(A)
    );
}
#[test]
fn sticky_and_unavailable_workspaces_have_no_workspace_order() {
    let mut s = state();
    let id = WindowId::new(1);
    let saved = s.capture_arrangement(&monitors());
    s.windows.get_mut(&id).unwrap().observed.membership =
        tessera_core::observed::WindowMembership::All;
    assert!(
        saved
            .plan(&s, &monitors(), true)
            .moves
            .iter()
            .all(|m| m.workspace.is_none())
    );
    s.windows.get_mut(&id).unwrap().observed.membership = WorkspaceId::new(1).into();
    assert!(
        saved
            .plan(&s, &monitors(), false)
            .moves
            .iter()
            .all(|m| m.workspace.is_none())
    );
    s.workspaces.remove(0);
    assert!(
        saved
            .plan(&s, &monitors(), true)
            .moves
            .iter()
            .all(|m| m.workspace.is_none())
    );
}
