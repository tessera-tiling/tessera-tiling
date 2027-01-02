// SPDX-License-Identifier: GPL-3.0-or-later
use crate::layout::commands_support::apply_and_confirm as apply_command;
use tessera_core::commands::{Command, CoreError, Direction, Effect};
use tessera_core::geometry::Rect;
use tessera_core::layout::bsp::BspTree;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::{ArrangementMode, OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

fn win(id: u64, output: u32, workspace: u32) -> Window {
    let mut w = Window::new(
        WindowId::new(id),
        OutputId::new(output),
        WorkspaceId::new(workspace),
    );
    w.observed.identity.instance = "test".into();
    w.observed.identity.class = "test".into();
    w.observed.client = Rect::new(0, 0, 100, 100);
    w
}

fn state() -> Session {
    let mut s = Session::default();
    s.set_work_area(OutputId::new(0), Rect::new(0, 0, 800, 600).unwrap());
    s.set_work_area(OutputId::new(1), Rect::new(800, 0, 800, 600).unwrap());
    s.set_output_layout(OutputId::new(0), LayoutId::Bsp);
    s
}

fn add(s: &mut Session, id: u64, output: u32, workspace: u32) {
    apply_command(s, Command::AddWindow(Box::new(win(id, output, workspace)))).unwrap();
}

fn order(s: &Session, output: u32) -> Vec<WindowId> {
    s.placements_for_output(OutputId::new(output))
        .unwrap()
        .into_iter()
        .map(|p| p.window)
        .collect()
}

#[test]
fn bsp_dwindle_insertion_and_workspace_output_trees_are_isolated() {
    let mut s = state();
    add(&mut s, 1, 0, 0);
    add(&mut s, 2, 0, 0);
    // The focused window does not decide where the next one goes.
    apply_command(&mut s, Command::SetActiveWindow(Some(WindowId::new(1)))).unwrap();
    add(&mut s, 3, 0, 0);
    add(&mut s, 4, 1, 0);
    add(&mut s, 5, 0, 1);
    assert_eq!(
        order(&s, 0),
        vec![WindowId::new(1), WindowId::new(2), WindowId::new(3)]
    );
    assert_eq!(order(&s, 1), vec![WindowId::new(4)]);
    apply_command(&mut s, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
    assert_eq!(order(&s, 0), vec![WindowId::new(5)]);
    apply_command(&mut s, Command::SelectWorkspace(WorkspaceId::new(0))).unwrap();
    assert_eq!(
        order(&s, 0),
        vec![WindowId::new(1), WindowId::new(2), WindowId::new(3)]
    );
}

#[test]
fn bsp_limit_and_eligibility_reconcile_without_losing_retained_tree() {
    let mut s = state();
    add(&mut s, 1, 0, 0);
    add(&mut s, 2, 0, 0);
    add(&mut s, 3, 0, 0);
    s.update_policy(|policy| policy.window_max_count = 2);
    assert_eq!(s.placements_for_output(OutputId::new(0)).unwrap().len(), 2);
    s.update_policy(|policy| policy.window_max_count = 0);
    assert_eq!(s.placements_for_output(OutputId::new(0)).unwrap().len(), 3);
    s.window_mut(WindowId::new(2))
        .unwrap()
        .model
        .set_rule_float(tessera_core::rules::FloatReason::ConfiguredFloating);
    assert_eq!(
        s.placements_for_output(OutputId::new(0))
            .unwrap()
            .iter()
            .map(|p| p.window)
            .collect::<Vec<_>>(),
        vec![WindowId::new(1), WindowId::new(3)]
    );
    s.window_mut(WindowId::new(2))
        .unwrap()
        .model
        .set_rule_float(tessera_core::rules::FloatReason::NotFloating);
    assert_eq!(s.placements_for_output(OutputId::new(0)).unwrap().len(), 3);
}

#[test]
fn a_window_added_while_the_area_refuses_it_gets_its_leaf_when_the_area_grows() {
    let mut s = state();
    let output = OutputId::new(0);
    s.set_work_area(output, Rect::new(0, 0, 1, 1).unwrap());
    add(&mut s, 1, 0, 0);
    let effects = apply_command(&mut s, Command::AddWindow(Box::new(win(2, 0, 0)))).unwrap();
    assert!(effects.contains(&Effect::Retile { output }), "{effects:?}");
    s.set_work_area(output, Rect::new(0, 0, 1000, 800).unwrap());
    assert_eq!(s.placements_for_output(output).unwrap().len(), 2);
}

#[test]
fn bsp_swap_changes_leaf_identities_not_geometry_and_stays_scoped() {
    let mut s = state();
    add(&mut s, 1, 0, 0);
    add(&mut s, 2, 0, 0);
    add(&mut s, 3, 0, 0);
    add(&mut s, 4, 1, 0);
    let before = order(&s, 0);
    let frames_before: Vec<_> = s
        .placements_for_output(OutputId::new(0))
        .unwrap()
        .into_iter()
        .map(|p| p.frame)
        .collect();
    apply_command(&mut s, Command::SetActiveWindow(Some(WindowId::new(1)))).unwrap();
    apply_command(&mut s, Command::Swap(Direction::Clockwise)).unwrap();
    let after = order(&s, 0);
    let frames_after: Vec<_> = s
        .placements_for_output(OutputId::new(0))
        .unwrap()
        .into_iter()
        .map(|p| p.frame)
        .collect();
    assert_eq!(frames_after, frames_before);
    assert_ne!(after, before);
    assert_eq!(order(&s, 1), vec![WindowId::new(4)]);
}

#[test]
fn bsp_tree_and_layout_options_survive_workspace_output_and_layout_switches() {
    let mut s = state();
    add(&mut s, 1, 0, 0);
    add(&mut s, 2, 0, 0);
    add(&mut s, 3, 0, 0);
    add(&mut s, 4, 1, 0);
    add(&mut s, 5, 0, 1);

    apply_command(&mut s, Command::SetActiveWindow(Some(WindowId::new(1)))).unwrap();
    apply_command(&mut s, Command::Swap(Direction::Clockwise)).unwrap();
    let reordered = order(&s, 0);
    assert_ne!(
        reordered,
        vec![WindowId::new(1), WindowId::new(2), WindowId::new(3)]
    );

    apply_command(&mut s, Command::SelectLayout(LayoutId::Tall)).unwrap();
    apply_command(&mut s, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
    apply_command(&mut s, Command::SelectLayout(LayoutId::Wide)).unwrap();
    apply_command(&mut s, Command::SelectWorkspace(WorkspaceId::new(0))).unwrap();
    assert_eq!(s.effective(None).layout(), LayoutId::Tall);
    assert_eq!(order(&s, 0), reordered);
    assert_eq!(order(&s, 1), vec![WindowId::new(4)]);

    apply_command(&mut s, Command::SelectLayout(LayoutId::Bsp)).unwrap();
    apply_command(&mut s, Command::SelectLayout(LayoutId::Tall)).unwrap();
    apply_command(&mut s, Command::SelectLayout(LayoutId::Bsp)).unwrap();
    assert_eq!(order(&s, 0), reordered);
    apply_command(&mut s, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
    assert_eq!(order(&s, 0), vec![WindowId::new(5)]);
}

#[test]
fn bsp_tree_serde_round_trip_preserves_topology_and_leaf_order() {
    let (a, b, c, d) = (
        WindowId::new(1),
        WindowId::new(2),
        WindowId::new(3),
        WindowId::new(4),
    );
    let mut tree = BspTree::new();
    tree.insert(a);
    tree.insert(b);
    tree.insert(c);
    tree.insert(d);
    assert!(tree.swap_windows(a, c));

    let json = serde_json::to_string(&tree).unwrap();
    let restored: BspTree = serde_json::from_str(&json).unwrap();

    assert_eq!(restored, tree);
    assert_eq!(restored.windows(), tree.windows());
    assert_eq!(restored.split_ratios(), tree.split_ratios());
    let area = Rect::new(0, 0, 800, 600).unwrap();
    assert_eq!(
        restored.placements(area).unwrap(),
        tree.placements(area).unwrap()
    );

    let empty: BspTree =
        serde_json::from_str(&serde_json::to_string(&BspTree::new()).unwrap()).unwrap();
    assert_eq!(empty, BspTree::new());
}

#[test]
fn bsp_focus_navigation_uses_tree_leaf_order() {
    let mut s = state();
    add(&mut s, 1, 0, 0);
    add(&mut s, 2, 0, 0);
    add(&mut s, 3, 0, 0);
    apply_command(&mut s, Command::SetActiveWindow(Some(WindowId::new(1)))).unwrap();
    apply_command(&mut s, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(s.active_window(), Some(WindowId::new(2)));
}

#[test]
fn capped_reflow_does_not_mutate_the_tree() {
    let mut s = state();
    add(&mut s, 1, 0, 0);
    add(&mut s, 2, 0, 0);
    add(&mut s, 3, 0, 0);
    apply_command(&mut s, Command::SetActiveWindow(Some(WindowId::new(3)))).unwrap();

    let full_before = s.placements_for_output(OutputId::new(0)).unwrap();
    s.update_policy(|policy| policy.window_max_count = 2);
    let capped = s.placements_for_output(OutputId::new(0)).unwrap();
    assert_eq!(capped.len(), 2);
    s.update_policy(|policy| policy.window_max_count = 0);

    let full_after = s.placements_for_output(OutputId::new(0)).unwrap();
    assert_eq!(full_after, full_before);
    assert_eq!(
        s.areas[&(WorkspaceId::new(0), OutputId::new(0))]
            .bsp
            .as_ref()
            .unwrap()
            .windows(),
        vec![WindowId::new(1), WindowId::new(2), WindowId::new(3)]
    );
}

#[test]
fn stateful_bsp_applies_screen_padding_and_frame_margins() {
    use tessera_core::geometry::Insets;
    use tessera_core::layout::{
        LayoutRequest, WindowFrameMargins, WindowTile, compute_layout_with_margins,
    };
    let mut s = state();
    s.update_policy(|policy| {
        policy.screen_padding.insets = Insets {
            top: 20,
            right: 20,
            bottom: 20,
            left: 20,
        };
        policy.window_frame_margins = WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 10,
        }
    });
    add(&mut s, 1, 0, 0);
    add(&mut s, 2, 0, 0);
    add(&mut s, 3, 0, 0);
    assert!(
        s.areas
            .get(&(WorkspaceId::new(0), OutputId::new(0)))
            .and_then(|a| a.bsp.as_ref())
            .is_some()
    );

    let frames: Vec<_> = s
        .placements_for_output(OutputId::new(0))
        .unwrap()
        .into_iter()
        .map(|p| (p.window, p.frame))
        .collect();
    // Padding 20 plus a 10px margin: 30px to the edges, 10px between panes.
    assert_eq!(
        frames,
        vec![
            (WindowId::new(1), Rect::new(30, 30, 365, 540).unwrap()),
            (WindowId::new(2), Rect::new(405, 30, 365, 265).unwrap()),
            (WindowId::new(3), Rect::new(405, 305, 365, 265).unwrap()),
        ]
    );

    // The stateful tree and the stateless layout agree on the same request.
    let tiles: Vec<_> = (1..=3)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect();
    let stateless = compute_layout_with_margins(LayoutRequest {
        frame_margins: s.policy.window_frame_margins,
        global_visible_window_count: 3,
        ..LayoutRequest::new(
            LayoutId::Bsp,
            Rect::new(0, 0, 800, 600).unwrap(),
            &tiles,
            &s.effective(Some(OutputId::new(0))).options,
        )
    })
    .unwrap();
    assert_eq!(
        stateless
            .iter()
            .map(|p| (p.window, p.frame))
            .collect::<Vec<_>>(),
        frames
    );
}

#[test]
fn stateful_bsp_reports_a_minimum_size_the_tree_cannot_honour() {
    use tessera_core::layout::WindowMinimumSize;
    let mut s = state();
    add(&mut s, 1, 0, 0);
    add(&mut s, 2, 0, 0);
    s.update_policy(|policy| {
        policy.window_minimum_size = WindowMinimumSize {
            width: 500,
            height: 0,
        }
    });
    assert!(
        matches!(s.placements_for_output(OutputId::new(0)), Err(CoreError::Layout(error)) if error.is_floor_refusal())
    );
}

/// A sticky window floats, so it is outside the active workspace's tree and
/// a swap from it finds no neighbour and changes nothing.
#[test]
fn bsp_swap_with_a_sticky_window_is_refused_and_leaves_the_tree_alone() {
    let mut s = state();
    add(&mut s, 1, 0, 0);
    let mut sticky = win(2, 0, 1);
    sticky.observed.membership = tessera_core::observed::WindowMembership::All;
    apply_command(&mut s, Command::AddWindow(Box::new(sticky))).unwrap();
    s.sync_bsp_trees();
    apply_command(&mut s, Command::SetActiveWindow(Some(WindowId::new(2)))).unwrap();
    assert_eq!(
        apply_command(
            &mut s,
            Command::SwapFocused {
                direction: Direction::Left,
            },
        ),
        Err(CoreError::NoWindowInDirection(Direction::Left))
    );
    assert_eq!(order(&s, 0), vec![WindowId::new(1)]);
}

#[test]
fn bsp_chain_with_default_ratios_equals_cascade_frames() {
    use tessera_core::layout::{
        LayoutOptions, LayoutRequest, WindowTile, compute_layout_with_bsp_tree,
        compute_layout_with_floors,
    };
    let options = LayoutOptions::default();
    let areas = [
        Rect::new(0, 0, 800, 600).unwrap(),
        Rect::new(1080, 30, 2560, 1410).unwrap(),
        Rect::new(0, 0, 600, 900).unwrap(),
    ];
    let floors: [&[u32]; 3] = [&[], &[0, 300, 0, 0, 0], &[200, 0, 150, 0, 0]];
    for area in areas {
        for count in 1..=5u64 {
            let mut tree = BspTree::new();
            for id in 1..=count {
                assert!(tree.insert(WindowId::new(id)));
            }
            let tiles: Vec<WindowTile> = tree
                .windows()
                .into_iter()
                .map(|window| WindowTile { window })
                .collect();
            for widths in floors {
                for heights in floors {
                    let request = || LayoutRequest::new(LayoutId::Bsp, area, &tiles, &options);
                    let stateless = compute_layout_with_floors(request(), widths, heights);
                    let stateful = compute_layout_with_bsp_tree(request(), &tree, widths, heights);
                    assert_eq!(stateless, stateful, "{count} windows in {area:?}");
                }
            }
        }
    }
}

/// Window 2 of the tree on output 0 trades with window 5, the second of output 1: each takes
/// the exact place of the other, so the frames of both outputs only change their owners.
#[test]
fn a_swap_across_outputs_trades_the_leaf_and_the_place_in_the_order() {
    let mut s = state();
    for (id, output) in [(1, 0), (2, 0), (3, 0), (4, 1), (5, 1), (6, 1)] {
        add(&mut s, id, output, 0);
    }
    s.sync_bsp_trees();
    let tree = s
        .areas
        .get_mut(&(WorkspaceId::new(0), OutputId::new(0)))
        .and_then(|area| area.bsp.as_mut())
        .unwrap();
    assert!(tree.set_split_ratio(0, 700));
    let frames = |s: &Session, output| {
        let placements = s.placements_for_output(OutputId::new(output)).unwrap();
        placements.into_iter().map(|p| p.frame).collect::<Vec<_>>()
    };
    let before = [0, 1].map(|output| frames(&s, output));
    let swap = |left, right| Command::SwapWindows {
        left: WindowId::new(left),
        right: WindowId::new(right),
    };

    let effects = apply_command(&mut s, swap(2, 5)).unwrap();
    assert_eq!(order(&s, 0), [1, 5, 3].map(WindowId::new));
    assert_eq!(order(&s, 1), [4, 2, 6].map(WindowId::new));
    assert_eq!([0, 1].map(|output| frames(&s, output)), before);
    let moved = |id, output| Effect::MoveWindowToOutput {
        window: WindowId::new(id),
        output: OutputId::new(output),
        operation: effects
            .iter()
            .find_map(|effect| match effect {
                Effect::MoveWindowToOutput {
                    window, operation, ..
                } if *window == WindowId::new(id) => Some(operation.clone()),
                _ => None,
            })
            .unwrap(),
    };
    assert_eq!(effects[..2], [moved(5, 0), moved(2, 1)]);
    assert_eq!(effects.len(), 4, "and the frames of both: {effects:?}");
    assert!(s.areas.values().all(|area| area.previous_main.is_none()));

    let settled = s.clone();
    assert_eq!(
        apply_command(&mut s, swap(2, 99)),
        Err(CoreError::UnknownWindow(WindowId::new(99)))
    );
    assert_eq!(s, settled);

    s.window_mut(WindowId::new(4))
        .unwrap()
        .model
        .set_user_float(true);
    assert_eq!(apply_command(&mut s, swap(1, 4)), Ok(Vec::new()));
    assert_eq!(order(&s, 0), [1, 5, 3].map(WindowId::new));
    assert_eq!(order(&s, 1), [2, 6].map(WindowId::new));
}

/// The tree of an output that shows another layout still holds the windows that left since.
#[test]
fn a_swap_into_a_kept_bsp_tree_leaves_one_leaf_per_window() {
    let mut s = state();
    s.update_policy(|policy| policy.arrangement = ArrangementMode::IndependentPerOutput);
    for id in 1..=3 {
        add(&mut s, id, 0, 0);
    }
    let (here, there) = (OutputId::new(0), OutputId::new(1));
    let show = |layout| Command::OnOutput {
        output: here,
        command: Box::new(Command::SelectLayout(layout)),
    };
    let [first, second, third] = [1, 2, 3].map(WindowId::new);
    let swap = |left, right| Command::SwapWindows { left, right };
    apply_command(&mut s, swap(first, second)).unwrap();
    apply_command(&mut s, show(LayoutId::Column)).unwrap();
    let away = Command::MoveWindowToOutput {
        window: second,
        output: there,
    };
    apply_command(&mut s, away).unwrap();

    apply_command(&mut s, swap(third, second)).unwrap();
    apply_command(&mut s, show(LayoutId::Bsp)).unwrap();

    assert_eq!(order(&s, 0), [first, second]);
    let area: u64 = s
        .placements_for_output(here)
        .unwrap()
        .iter()
        .map(|placed| u64::from(placed.frame.width()) * u64::from(placed.frame.height()))
        .sum();
    assert_eq!(area, 800 * 600, "the two tiles fill the output");
}

/// An observation during a drag takes the leaf of the dragged window out of the tree.
#[test]
fn a_dragged_window_returns_to_its_leaf_with_the_splits_around_it() {
    let mut s = state();
    for id in 1..=3 {
        add(&mut s, id, 0, 0);
    }
    s.sync_bsp_trees();
    let (dragged, area) = (WindowId::new(2), (WorkspaceId::new(0), OutputId::new(0)));
    let tree = |s: &Session| s.areas[&area].bsp.clone().unwrap();
    s.areas
        .get_mut(&area)
        .and_then(|area| area.bsp.as_mut())
        .unwrap()
        .set_split_ratio(1, 700);
    let before = tree(&s);
    let origin = s.drag_origin(dragged).unwrap();

    s.window_mut(dragged).unwrap().observed.output = OutputId::new(1);
    s.sync_bsp_trees();
    assert_eq!(tree(&s).windows(), [1, 3].map(WindowId::new), "the setup");
    let away = s.clone();
    s.window_mut(dragged).unwrap().observed.output = OutputId::new(0);
    s.sync_bsp_trees();
    assert_eq!(
        tree(&s).windows(),
        [1, 3, 2].map(WindowId::new),
        "the setup"
    );

    for mut s in [away, s] {
        s.return_to_origin(origin.clone());
        s.sync_bsp_trees();
        assert_eq!(tree(&s), before);
    }
}

/// A tree of the windows 1 to `windows`.
fn grow(tree: &mut BspTree, windows: u64) {
    for id in 1..=windows {
        tree.insert(WindowId::new(id));
    }
}

#[test]
fn positions_that_wait_for_their_windows_are_stored_until_a_split_changes() {
    let waiting = |windows| {
        let mut tree = BspTree::new();
        tree.remember(&[300, 620]);
        grow(&mut tree, windows);
        tree
    };
    for windows in 0..=3 {
        assert_eq!(waiting(windows).stored_ratios(), [300, 620], "{windows}");
    }
    assert_eq!(waiting(4).stored_ratios(), [300, 620, 500]);

    let mut moved = waiting(2);
    moved.set_split_ratio(0, 700);
    assert_eq!(moved.stored_ratios(), [700]);
    let mut equal = waiting(2);
    equal.equalize();
    assert_eq!(equal.stored_ratios(), [500]);
}

#[test]
fn flips_wait_for_a_tree_of_the_shape_they_describe() {
    let area = Rect::new(0, 0, 800, 600).unwrap();
    for (windows, applied) in [(1, false), (2, false), (3, true)] {
        let (mut tree, mut plain) = (BspTree::new(), BspTree::new());
        tree.remember_flips(&[false, true]);
        grow(&mut tree, windows);
        grow(&mut plain, windows);
        assert_eq!(tree.stored_flips(), [false, true], "{windows}");
        let flipped = tree.placements(area) != plain.placements(area);
        assert_eq!(flipped, applied, "{windows}");
    }

    let mut tree = BspTree::new();
    tree.remember_flips(&[false, true]);
    grow(&mut tree, 4);
    assert_eq!(tree.stored_flips(), [false, true, false]);
    assert!(tree.flip_split(1));
    assert_eq!(tree.stored_flips(), [false; 3]);

    let mut larger = BspTree::new();
    grow(&mut larger, 4);
    larger.remember_flips(&[true]);
    assert!(!larger.stored_flips().contains(&true));
}
