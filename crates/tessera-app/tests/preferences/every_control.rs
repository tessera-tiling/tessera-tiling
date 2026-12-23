// SPDX-License-Identifier: GPL-3.0-or-later
//! Walks every control of every Preferences page over a session with two monitors, a layout per
//! workspace and per monitor, and stored splits. A control that has no effect fails here.
use std::collections::BTreeSet;

use tessera_app_test_support::assert_eq;
use tessera_app_test_support::control_walk::{
    Desk, layouts_per_monitor_after_a_restore, restore_layouts_and_undo,
    undo_a_change_that_failed_once_saved, undo_a_layout, undo_from_another_workspace, walk,
};
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::{ArrangementChoice, Platform, PreferencesChange};

const DESK: &str = include_str!("every_control/desk.yml");

/// The settings the walk finds no row for. The rules page draws its settings outside of rows, and
/// the walk drives them there; the desk of the walk does not offer the others.
const WITHOUT_A_ROW: &[ControlId] = &[
    ControlId::McpEnabled,
    ControlId::McpMode,
    ControlId::McpToolsScope,
    ControlId::RuleBlacklist,
    ControlId::RuleSmallThreshold,
    ControlId::RuleSmallWindows,
];

/// Every named row on the public desk should accept input in some state.
/// Each exception must name the setting and explain why it stays disabled.
const ALWAYS_DISABLED: &[(ControlId, &str)] = &[];

#[rstest::rstest]
#[case::macos(Platform::MacOs)]
#[case::linux(Platform::Linux)]
#[case::windows(Platform::Windows)]
fn every_control_has_the_effect_it_shows(#[case] platform: Platform) {
    let found = walk(Desk::public(DESK, platform));

    assert_eq!(found.faults, BTreeSet::new());

    let unexercised: BTreeSet<_> = found
        .settings
        .difference(&found.exercised)
        .copied()
        .collect();
    let expected = ALWAYS_DISABLED.iter().map(|(id, _)| id.id()).collect();
    assert_eq!(unexercised, expected);

    for control in [ControlId::NotifyNewVersion, ControlId::CheckNewVersion] {
        assert!(found.settings.contains(control.id()), "{control:?}");
    }

    let missing: BTreeSet<&str> = ControlId::ALL
        .iter()
        .map(|setting| setting.id())
        .filter(|setting| !found.settings.contains(setting))
        .collect();
    let expected = WITHOUT_A_ROW.iter();
    assert_eq!(missing, expected.map(|setting| setting.id()).collect());
}

#[test]
fn undo_every_control_in_a_temporary_home() {
    let checked = tessera_app_test_support::control_walk::undo_every_control(Desk::public(
        DESK,
        Platform::Linux,
    ));
    assert!(
        checked.contains(ControlId::NotifyNewVersion.id()),
        "{checked:?}"
    );
    assert!(
        checked.contains(ControlId::MouseResizesWindows.id()),
        "{checked:?}"
    );
    assert!(checked.contains(ControlId::TilingGap.id()), "{checked:?}");
}

#[test]
fn restore_desk() {
    tessera_app_test_support::control_walk::restore_desk(Desk::public(DESK, Platform::Linux));
}

/// The workspace that is not in use has its own layout on one monitor.
const OTHER_WORKSPACE: &str = r#"layouts: [tall, column, wide]
per-workspace-layouts: true
tessera-workspace-layouts:
  "1":
    layout: wide
    outputs:
      22222222-BBBB-4BBB-8BBB-222222222222: column
"#;

#[rstest::rstest]
#[case::one_layout_for_all_monitors(ArrangementChoice::Shared)]
#[case::one_layout_per_monitor(ArrangementChoice::IndependentPerOutput)]
fn a_restored_layouts_page_has_one_layout_for_all_monitors(#[case] arrangement: ArrangementChoice) {
    let mut desk = Desk::public(OTHER_WORKSPACE, Platform::Linux);
    desk.arrangement = arrangement;

    let [before, restored, undone] = restore_layouts_and_undo(desk);

    assert_eq!(before.0, arrangement);
    assert_eq!(restored.0, ArrangementChoice::Shared);
    assert_eq!(undone, before);
}

/// With one layout for all monitors the restore leaves the layout of the single monitor in the
/// file; with one per monitor it restores that one too.
#[rstest::rstest]
#[case::one_layout_for_all_monitors(ArrangementChoice::Shared, LayoutId::Column)]
#[case::one_layout_per_monitor(ArrangementChoice::IndependentPerOutput, LayoutId::Tall)]
fn the_page_shows_the_layouts_that_come_back_after_a_restore(
    #[case] arrangement: ArrangementChoice,
    #[case] on_b: LayoutId,
) {
    let mut desk = Desk::public(OTHER_WORKSPACE, Platform::Linux);
    desk.arrangement = arrangement;

    let [shown, in_force] = layouts_per_monitor_after_a_restore(desk, 1);

    assert_eq!(shown.1[&(1, "A")], LayoutId::Tall);
    assert_eq!(shown.1[&(1, "B")], on_b);
    assert_eq!(in_force, shown);
}

/// The layout of one monitor also turns one layout per monitor on, and the layout of a workspace
/// also takes the place of the ones of its monitors.
#[rstest::rstest]
#[case::of_one_monitor(
    ArrangementChoice::Shared,
    PreferencesChange::SetWorkspaceOutputLayout {
        workspace: 1,
        output: "B".to_owned(),
        layout: LayoutId::Tall,
    }
)]
#[case::of_the_workspace(
    ArrangementChoice::IndependentPerOutput,
    PreferencesChange::SetWorkspaceLayout { workspace: 1, layout: LayoutId::Tall }
)]
fn undoing_a_layout_brings_back_what_it_changed_along(
    #[case] arrangement: ArrangementChoice,
    #[case] pick: PreferencesChange,
) {
    let mut desk = Desk::public(OTHER_WORKSPACE, Platform::Linux);
    desk.arrangement = arrangement;

    let [before, picked, undone] = undo_a_layout(desk, pick);

    assert_eq!(before.1[&(1, "B")], LayoutId::Column);
    assert_eq!(picked.0, ArrangementChoice::IndependentPerOutput);
    assert_eq!(picked.1[&(1, "B")], LayoutId::Tall);
    assert_eq!(undone, before);
}

/// The other workspace shows the picked value by itself, and an undo does not write to it.
#[rstest::rstest]
#[case::layout(PreferencesChange::SelectLayout(LayoutId::Wide))]
#[case::main_pane(PreferencesChange::SetMainPaneRatio(63))]
fn an_undo_leaves_the_layout_of_another_workspace_alone(#[case] pick: PreferencesChange) {
    let sent = undo_from_another_workspace(Desk::public(DESK, Platform::Linux), pick);

    assert_eq!(sent, []);
}

#[test]
fn an_undo_brings_the_one_layout_of_all_workspaces_back_from_each_of_them() {
    let desk = Desk::public(
        "layouts: [tall, column, wide]\nper-workspace-layouts: false\n",
        Platform::Linux,
    );
    let pick = PreferencesChange::SelectLayout(LayoutId::Wide);

    let sent = undo_from_another_workspace(desk, pick);

    assert_eq!(sent, [PreferencesChange::SelectLayout(LayoutId::Tall)]);
}

/// The notice of the change before it is gone: its button would undo another change.
#[rstest::rstest]
#[case::of_the_gap(false)]
#[case::of_a_restore(true)]
fn an_undo_takes_back_the_change_that_was_saved_and_then_failed(#[case] restore: bool) {
    let desk = Desk::public(DESK, Platform::Linux);

    let ([first, second, undone], offered) = undo_a_change_that_failed_once_saved(desk, restore);

    assert!(second.0 && second.1 != first.1, "{second:?}");
    assert_eq!(undone, first);
    assert!(!offered);
}

#[test]
fn undo_preserves_unread_edit() {
    tessera_app_test_support::control_walk::undo_preserves_unread_edit(Desk::public(
        DESK,
        Platform::Linux,
    ));
}

#[rstest::rstest]
fn every_action_saved_setting(
    #[values(Platform::Linux, Platform::Windows, Platform::MacOs)] platform: Platform,
) {
    for (id, control) in [
        ("toggle-tiling", ControlId::Tiling),
        ("toggle-focus-follows-mouse", ControlId::FocusFollowsMouse),
        ("toggle-new-windows-to-main", ControlId::NewWindowsToMain),
        ("increase-window-max-count", ControlId::MaxCount),
        ("decrease-window-max-count", ControlId::MaxCount),
    ] {
        let config = if id == "decrease-window-max-count" {
            "layouts: [tall, wide]\nwindow-max-count: 2\n"
        } else {
            "layouts: [tall, wide]\n"
        };
        tessera_app_test_support::control_walk::saved_action(
            Desk::public(config, platform),
            id,
            control,
        );
    }
}

#[test]
fn monitor_return_survives_a_restart() {
    use tessera_ui::preferences::{edit::Edit, navigation::SectionId};
    use tessera_ui::toolkit::component::{NodeKind, NodeState};

    Desk::public(DESK, Platform::Linux).with_restart(SectionId::Session, |bench, restart| {
        let tree = bench.tree();
        let switch = tree.nodes().find(|node| {
            node.kind == NodeKind::Switch && node.id.key("row") == Some(ControlId::ReturnMonitor.id())
        }).expect("monitor return switch");
        assert!(switch.enabled);
        let wanted = !bench.model().general.return_windows_with_monitor;
        let before = bench.saved();
        bench.edit(&(switch.id.clone(), Edit::Toggle(wanted)));
        assert!(matches!(bench.sent.last(), Some((PreferencesChange::SetReturnMonitor(on), Ok(()))) if *on == wanted));
        assert_ne!(bench.saved(), before);
        for desk in [&*bench, &restart()] {
            assert_eq!(desk.model().general.return_windows_with_monitor, wanted);
            assert_eq!(desk.tree().get(&switch.id).unwrap().state, NodeState::Checked(wanted));
        }
    });
}

#[test]
fn shortcut_copy_returns_grouped_keycaps_without_changing_bindings() {
    use tessera_ui::preferences::{edit::Edit, navigation::SectionId};
    Desk::public(DESK, Platform::Linux).exercise(SectionId::Shortcuts, |bench| {
        let id = bench
            .tree()
            .nodes()
            .find(|node| node.id.name() == Some("copy-markdown"))
            .expect("copy shortcuts")
            .id
            .clone();
        let saved = bench.saved();
        bench.edit(&(id, Edit::Press));
        let text = bench.take_copy();
        assert!(text.starts_with("## "));
        assert!(
            text.lines().any(|line| line.starts_with("- **")
                && line.contains("**: `")
                && line.ends_with('`'))
        );
        assert_eq!(saved, bench.saved());
    });
}

/// A row on its own is insufficient. Require a driver and the corresponding session change.
#[test]
fn update_size_and_panel_controls_reach_the_session() {
    use tessera_app_test_support::control_walk::inputs;
    use tessera_ui::preferences::{edit::Edit, navigation::SectionId};
    use tessera_ui::toolkit::component::NodeKind;

    for (section, row, kind) in [
        (
            SectionId::Application,
            Some(ControlId::NotifyNewVersion),
            NodeKind::Switch,
        ),
        (
            SectionId::Application,
            Some(ControlId::CheckNewVersion),
            NodeKind::Button,
        ),
        (
            SectionId::Layouts,
            Some(ControlId::MainPaneRatio),
            NodeKind::Number,
        ),
        (SectionId::Shortcuts, None, NodeKind::Button),
    ] {
        Desk::public(DESK, Platform::Linux).exercise(section, |b| {
            let tree = b.tree();
            let node = tree
                .nodes()
                .find(|n| {
                    n.enabled
                        && n.kind == kind
                        && match row {
                            Some(id) => n.id.key("row") == Some(id.id()),
                            None => n.id.name() == Some("cheat-sheet"),
                        }
                })
                .unwrap_or_else(|| panic!("missing {section:?} {row:?}"));
            let (edit, _) = inputs(node).into_iter().next().expect("missing driver");
            let expected = match (row, &edit) {
                (Some(ControlId::NotifyNewVersion), Edit::Toggle(on)) => {
                    PreferencesChange::SetNotifyNewVersion(*on)
                }
                (Some(ControlId::CheckNewVersion), Edit::Press) => {
                    PreferencesChange::CheckNewVersion
                }
                (Some(ControlId::MainPaneRatio), Edit::Number(size)) => {
                    PreferencesChange::SetMainPaneRatio(*size)
                }
                (None, Edit::Press) => PreferencesChange::ShowShortcuts,
                _ => panic!("wrong driver for {}", node.id),
            };
            let start = b.sent.len();
            b.edit(&(node.id.clone(), edit));
            assert_eq!(&b.sent[start..], &[(expected, Ok(()))]);
        });
    }
}
