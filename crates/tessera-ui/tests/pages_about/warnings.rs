// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

fn warnings_card(page: &TreeNode) -> &TreeNode {
    card_of(group_of(page, "warnings"))
}

/// The title of every row of the Warnings card, in the order the card lists them.
fn line_ids(card: &TreeNode) -> Vec<String> {
    card.children
        .iter()
        .map(|row| row.text.as_ref().expect("a title").id.clone())
        .collect()
}

#[test]
fn warnings_list_unknown_monitors_and_problems() {
    let monitors = |page: &TreeNode| {
        let card = card_of(group_of(page, "session"));
        find(card, &card.id.keyed("row", "monitors")).children[0].clone()
    };

    let mut blind = troubled();
    blind
        .debug
        .diagnostic_summary
        .as_mut()
        .expect("the session reported a snapshot")
        .outputs
        .clear();
    let reached = built(&blind);
    let unreached = built(&unreached(blind));

    let unknown = monitors(&unreached);
    assert_eq!(
        unknown.text.as_ref().expect("a reason").id,
        "ui-about-unknown",
        "a snapshot with no monitor says unknown, never a blank"
    );
    assert_eq!(unknown.state, NodeState::None);
    let seen = built(&troubled());
    assert_eq!(
        monitors(&seen).state,
        NodeState::Text("DP-1, HDMI-1".to_owned()),
        "two monitors are one text"
    );

    assert_eq!(
        line_ids(warnings_card(&unreached)),
        line_ids(warnings_card(&reached)),
        "a window manager out of reach adds no warning line of its own: the integration leads instead"
    );
    assert_eq!(
        line_ids(warnings_card(&unreached)),
        [
            "ui-debug-divergence-wrong-workspace",
            "ui-debug-workspace-index-out-of-range",
            "hud-problem-keys",
            "ui-about-warning-save-failed-title"
        ],
        "the problems stay listed whatever the monitors say"
    );
}

#[test]
fn the_conflicts_warning_is_one_row_with_the_button_beside_its_line() {
    let mut model = troubled();
    model.shortcuts.collisions = ["<Alt>space", "<Super>l", "<Super>d"]
        .into_iter()
        .zip(ShortcutAction::ALL)
        .map(|(accelerator, action)| ShortcutCollisionRow {
            command: action.action_id().to_owned(),
            accelerator: accelerator.to_owned(),
            owner: "the desktop".to_owned(),
        })
        .collect();
    let page = built(&model);
    let card = warnings_card(&page);

    let ids = line_ids(card);
    let count = |wanted: &str| ids.iter().filter(|id| *id == wanted).count();
    assert_eq!(
        count("hud-problem-keys"),
        1,
        "three collisions are one row, never one row each: {ids:?}"
    );
    let row = find(card, &card.id.keyed("row", "conflicts"));
    assert_eq!(
        row.text.as_ref().expect("a count").args,
        [("count", TextArg::Count(3))],
        "the row carries the number of conflicts"
    );
    let button = row.children.last().expect("the row holds children");
    assert_eq!(
        button.kind,
        NodeKind::Button,
        "the way to Shortcuts ends the row"
    );
    let (row_id, button_id, line_id) = (
        row.id.clone(),
        button.id.clone(),
        row.id.child("description"),
    );
    let frames = frames_of(&tree_of(page));
    let (button, line) = (rect_of(&frames, &button_id), rect_of(&frames, &line_id));
    assert!(
        button.x >= line.x + line.width,
        "the button trails the line in {row_id}: {button:?} {line:?}"
    );
}

/// The Warnings card speaks one accessible line per row: the note joined to the row's title
/// with an em dash, and the title alone when the row carries no note.
#[test]
fn each_warnings_row_is_one_accessible_line_of_its_title_and_note() {
    let localizer = Localizer::with_locale("en");
    let page = built(&troubled());
    let card = warnings_card(&page);
    assert_eq!(
        card.accessible_name
            .as_ref()
            .expect("the card speaks its rows")
            .resolve(&localizer),
        concat!(
            "Window 0x00000042 (Firefox) is on Workspace 3 instead of Workspace 1. ",
            "Tessera gave up after 3 attempts.\n",
            "A saved layout names workspace index 7, which this desktop does not have. ",
            "It is ignored.\n",
            "The system refused one shortcut. — Another program may already use the same keys.\n",
            "Saving failed — read-only file system",
        )
    );
}

#[test]
fn problem_rows_offer_recovery() {
    let mut model = troubled();
    model.debug.last_write_failure = Some("disk full".into());
    let page = built(&model);
    let card = warnings_card(&page);
    let save = card
        .children
        .iter()
        .find(|row| row.text.as_ref().unwrap().id.contains("save-failed"))
        .unwrap();
    assert!(save.children.len() == 2);
}

#[test]
fn problem_log_folder_is_first_in_help() {
    let mut model = troubled();
    model.debug.log_folder = Some("test logs".into());
    let page = built(&model);
    let help = card_of(page.children.last().unwrap());
    assert_eq!(help.children[0].text.as_ref().unwrap().id, "ui-problem-log");
}

#[test]
fn problem_sheet_reloads_without_writing() {
    use tessera_ui::preferences::pages::dialogs::{
        self, DialogRequest, DialogResult, DialogsState,
    };
    use tessera_ui::preferences::{PreferencesChange, edit::Edit};
    let mut dialogs = DialogsState::default();
    dialogs
        .open(DialogRequest::FileWarnings(vec![
            "1  unknown".into(),
            "3  ignored".into(),
            "no line".into(),
        ]))
        .unwrap();
    let sheet = dialogs.tree().unwrap().root();
    let button = dialogs::confirm_button_id(&sheet.id);
    assert!(matches!(
        dialogs.on_event(&button, Edit::Press),
        DialogResult::Submit(PreferencesChange::ReloadConfiguration)
    ));
}
