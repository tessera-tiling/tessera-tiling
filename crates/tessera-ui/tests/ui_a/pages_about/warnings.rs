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
    let row = &help.children[0];
    assert_eq!(row.text.as_ref().unwrap().id, "ui-problem-log");
    let folder = NodeState::Text("test logs".to_owned());
    assert!(nodes(row).iter().any(|node| node.state == folder));

    use tessera_ui::preferences::pages::about_state::AboutPageState;
    use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
    use tessera_ui::preferences::{PreferencesChange, edit::Edit};
    let mut state = AboutPageState::new(window(), Rc::new(move || model.clone()), english());
    let page = state.tree().root().clone();
    let help = card_of(find(&page, &page.id.child("help")));
    let button = nodes(&help.children[0])
        .into_iter()
        .find(|node| node.kind == NodeKind::Button)
        .expect("the row opens the folder")
        .id
        .clone();
    let asked = state
        .handle_event(&button, Edit::Press)
        .expect("the page answers the press");
    assert!(matches!(
        asked.as_slice(),
        [PageEffect::Submit(PreferencesChange::OpenLogFolder)]
    ));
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

use tessera_ui::preferences::problems::{Problem, notice, present_problems};
use tessera_ui::preferences::{FileWarning, UnusedReason};

/// A healthy session with these problems and no other warning.
fn with_problems(problems: &[Problem]) -> PreferencesModel {
    let mut model = model();
    for problem in problems {
        match problem {
            Problem::Save => model.debug.last_write_failure = Some("disk full".into()),
            Problem::Shortcuts => {
                model.shortcuts.collisions = troubled().shortcuts.collisions;
                let mut other = model.shortcuts.collisions[0].clone();
                other.command = ShortcutAction::ALL[1].action_id().to_owned();
                model.shortcuts.collisions.push(other);
            }
            Problem::Settings => {
                model.debug.file_warnings = [
                    ("3  first-key: unknown", "first-key", UnusedReason::Unknown),
                    ("second-key: too large", "second-key", UnusedReason::Value),
                ]
                .map(|(row, name, kind)| FileWarning {
                    row: row.into(),
                    report_row: row.into(),
                    name: name.into(),
                    kind,
                })
                .into();
            }
            Problem::Arrangement => {
                model.debug.first_arrangement_failure = Some("no answer".into());
            }
        }
    }
    model
}

const EVERY_PROBLEM: [Problem; 4] = [
    Problem::Shortcuts,
    Problem::Save,
    Problem::Settings,
    Problem::Arrangement,
];

/// The page and the notice count the same things: the row and the notice of a problem say one
/// sentence with one number.
#[rstest::rstest]
#[case::save(Problem::Save, "Saving failed", "disk full")]
#[case::shortcuts(Problem::Shortcuts, "The system refused 2 shortcuts.", "same keys")]
#[case::settings(
    Problem::Settings,
    "2 settings in the file were not used",
    "second-key"
)]
#[case::arrangement(
    Problem::Arrangement,
    "The first window arrangement failed.",
    "no answer"
)]
fn a_problem_alone_has_one_row_and_one_notice(
    #[case] problem: Problem,
    #[case] title: &str,
    #[case] cause: &str,
) {
    let english = Localizer::with_locale("en");
    let model = with_problems(&[problem]);
    assert_eq!(present_problems(&model), [problem]);
    let page = built(&model);
    let card = warnings_card(&page);
    assert_eq!(card.children.len(), 1);
    let row = card.accessible_name.as_ref().unwrap().resolve(&english);
    assert!(row.contains(title) && row.contains(cause), "{row}");
    let told = notice(&model, &[problem], false, false, false, true, &english).text;
    assert!(
        !told.contains("About & Diagnostics"),
        "the button names the page: {told}"
    );
    if problem == Problem::Save {
        assert!(!told.contains(cause), "{told}");
    } else {
        assert!(told.contains(title) && told.contains(cause), "{told}");
    }
}

/// Two problems at the start are one notice: it counts them, names both and has one button.
#[test]
fn two_problems_share_one_notice_that_leads_to_the_issues() {
    use tessera_ui::preferences::navigation::SectionId;
    let english = Localizer::with_locale("en");
    let model = with_problems(&[Problem::Shortcuts, Problem::Settings]);
    let problems = present_problems(&model);
    assert_eq!(problems, [Problem::Shortcuts, Problem::Settings]);
    let told = notice(&model, &problems, true, false, false, true, &english);
    let lines: Vec<_> = told.text.lines().collect();
    assert_eq!(
        lines,
        [
            "2 notices at start",
            "The system refused 2 shortcuts.",
            "2 settings in the file were not used",
        ]
    );
    let (button, second) = told.actions.expect("a button");
    assert_eq!(button.label.resolve(&english), "View issues");
    assert_eq!(
        button.action,
        tessera_ui::tray::TrayAction::OpenPage(SectionId::About)
    );
    assert!(second.is_none());
}

/// The name of the setting is in the text of the card, never in its title; the line number and
/// the reason of the loader stay on the page.
#[rstest::rstest]
#[case::unknown(
    UnusedReason::Unknown,
    "Unknown setting in the settings file",
    "Tessera does not know “margns”. The other settings are in use."
)]
#[case::value(
    UnusedReason::Value,
    "Value that is not valid in the settings file",
    "Tessera cannot use the value of “margns”. The other settings are in use."
)]
fn the_notice_of_one_unused_setting_has_a_title_and_one_sentence(
    #[case] kind: UnusedReason,
    #[case] title: &str,
    #[case] sentence: &str,
) {
    let mut model = model();
    model.debug.file_warnings = vec![FileWarning {
        row: "156  margns — reason".into(),
        report_row: "156  margns — reason".into(),
        name: "margns".into(),
        kind,
    }];
    let english = Localizer::with_locale("en");
    let told = notice(
        &model,
        &[Problem::Settings],
        true,
        false,
        false,
        true,
        &english,
    );
    let plain =
        |text: &Option<String>| text.as_ref().unwrap().replace(['\u{2068}', '\u{2069}'], "");
    assert_eq!(plain(&told.title), title);
    assert_eq!(plain(&told.detail), sentence);
    assert_eq!(told.level, tessera_ui::toolkit::component::Level::Warning);
    let mixed = [Problem::Settings, Problem::Save];
    let worst = notice(&model, &mixed, true, false, false, true, &english);
    assert_eq!(
        worst.level,
        tessera_ui::toolkit::component::Level::Failure,
        "a failed save beside it is worse"
    );
}

/// The notice says that the other settings are in use only when it names every unused one.
#[rstest::rstest]
#[case::all_named(2, true, true)]
#[case::one_not_named(3, true, false)]
#[case::one_told_at_an_earlier_start(1, false, false)]
fn the_other_settings_are_in_use_only_when_all_unused_ones_are_named(
    #[case] unused: usize,
    #[case] rest: bool,
    #[case] says: bool,
) {
    let mut model = model();
    model.debug.file_warnings = (0..unused)
        .map(|n| FileWarning {
            row: format!("{n}  key-{n}: unknown"),
            report_row: format!("{n}  key-{n}: unknown"),
            name: format!("key-{n}"),
            kind: UnusedReason::Unknown,
        })
        .collect();
    let english = Localizer::with_locale("en");
    let told = notice(
        &model,
        &[Problem::Settings],
        true,
        false,
        false,
        rest,
        &english,
    )
    .text;
    assert_eq!(
        told.contains("The other settings are in use."),
        says,
        "{told}"
    );
}

#[test]
fn the_page_has_every_problem_at_once_and_none_in_a_healthy_session() {
    assert_eq!(present_problems(&model()), []);
    let model = with_problems(&EVERY_PROBLEM);
    assert_eq!(present_problems(&model), EVERY_PROBLEM);
    let page = built(&model);
    assert_eq!(warnings_card(&page).children.len(), 4);
    let mut ids: Vec<_> = nodes(&page).into_iter().map(|node| &node.id).collect();
    let all = ids.len();
    ids.sort_by_key(|id| format!("{id:?}"));
    ids.dedup();
    assert_eq!(ids.len(), all, "no two nodes have one id");
}

/// A file that two systems share has selectors for the other one.
#[test]
fn a_selector_for_another_system_is_no_problem() {
    let mut model = troubled();
    model.shortcuts.collisions.clear();
    model.debug.last_write_failure = None;
    assert!(
        !model
            .debug
            .diagnostic_summary
            .as_ref()
            .unwrap()
            .config_warnings
            .is_empty()
    );
    assert_eq!(present_problems(&model), []);
}

/// The button of each row, and what the page says once the session answered.
#[test]
fn the_button_of_each_row_asks_for_its_recovery_and_the_answer_is_said() {
    use std::cell::RefCell;
    use tessera_ui::preferences::pages::about_state::{AboutPageState, StatusMessage};
    use tessera_ui::preferences::pages::dialogs::DialogRequest;
    use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
    use tessera_ui::preferences::{ChangeFailure, PreferencesChange, edit::Edit};

    let session = Rc::new(RefCell::new(with_problems(&EVERY_PROBLEM)));
    let snapshot = Rc::clone(&session);
    let mut page = AboutPageState::new(
        window(),
        Rc::new(move || snapshot.borrow().clone()),
        english(),
    );
    let press = |page: &mut AboutPageState, key: &str| {
        let root = page.tree().root().clone();
        let card = warnings_card(&root);
        let button = nodes(find(card, &card.id.keyed("row", key)))
            .into_iter()
            .find(|node| node.kind == NodeKind::Button)
            .expect("the row has a button")
            .id
            .clone();
        page.handle_event(&button, Edit::Press)
            .expect("the page answers the press")
    };
    let changes = |effects: Vec<PageEffect>| match effects.as_slice() {
        [PageEffect::Submit(change)] => change.clone(),
        other => panic!("one change, not {other:?}"),
    };
    assert_eq!(
        changes(press(&mut page, "save-failed")),
        PreferencesChange::SaveNow
    );
    assert_eq!(
        changes(press(&mut page, "arrangement")),
        PreferencesChange::ReevaluateWindows
    );
    assert!(matches!(
        press(&mut page, "conflicts").as_slice(),
        [PageEffect::ShowShortcutConflicts]
    ));
    assert!(matches!(
        press(&mut page, "file").as_slice(),
        [PageEffect::Ask(DialogRequest::FileWarnings(lines))] if lines.len() == 2
    ));

    let refused = Err(ChangeFailure::Rejected("disk full".into()));
    page.change_answered(&PreferencesChange::SaveNow, &refused);
    let said = page.status().line().unwrap().clone();
    assert!(said.failure);
    assert_eq!(warnings_card(page.tree().root()).children.len(), 4);

    for (change, solved, id, left) in [
        (
            PreferencesChange::SaveNow,
            Problem::Save,
            "ui-problem-saved",
            3,
        ),
        (
            PreferencesChange::ReevaluateWindows,
            Problem::Arrangement,
            "ui-problem-arranged",
            2,
        ),
    ] {
        match solved {
            Problem::Save => session.borrow_mut().debug.last_write_failure = None,
            _ => session.borrow_mut().debug.first_arrangement_failure = None,
        }
        page.change_answered(&change, &Ok(()));
        let said = page.status().line().unwrap().clone();
        assert!(!said.failure);
        assert_eq!(
            said.message,
            StatusMessage::Catalog(tessera_i18n::Message::from_bundle(id))
        );
        assert_eq!(warnings_card(page.tree().root()).children.len(), left);
    }
}

/// The sheet keeps the number of a line beside its reason, and a reason without a number alone.
#[test]
fn the_sheet_lists_each_ignored_setting() {
    use tessera_ui::preferences::pages::dialogs::file_warnings;
    let lines = ["1  a: unknown", "12  b: too large", "c: a whole section"].map(String::from);
    let sheet = file_warnings(&window(), &lines);
    let shown: Vec<String> = nodes(&sheet)
        .into_iter()
        .filter_map(|node| node.text.as_ref())
        .map(|text| text.resolve(&Localizer::with_locale("en")))
        .collect();
    for part in ["a: unknown", "b: too large", "c: a whole section"] {
        let hits = shown.iter().filter(|text| text.contains(part)).count();
        assert_eq!(hits, 1, "{part} in {shown:?}");
    }
    assert!(shown.iter().any(|text| text.contains("12")), "{shown:?}");
}
