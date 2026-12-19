// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera session save|restore|list|show|delete|rename` parses into its mode, with
//! `--json` accepted before and after the action.

use rstest::rstest;
use tessera_app::cli::SessionAction;
use tessera_app::{CliMode, message_ids, parse_args};

fn work() -> String {
    "work".to_owned()
}

#[rstest]
#[case::save(&["session", "save", "work"], SessionAction::Save { name: work(), replace: false })]
#[case::save_replace(&["session", "save", "work", "--replace"], SessionAction::Save { name: work(), replace: true })]
#[case::restore(&["session", "restore", "work"], SessionAction::Restore { name: work(), no_launch: false })]
#[case::restore_no_launch(&["session", "restore", "work", "--no-launch"], SessionAction::Restore { name: work(), no_launch: true })]
#[case::list(&["session", "list"], SessionAction::List)]
#[case::show(&["session", "show", "work"], SessionAction::Show { name: work() })]
#[case::delete(&["session", "delete", "work"], SessionAction::Delete { name: work(), force: false })]
#[case::delete_force(&["session", "delete", "work", "--force"], SessionAction::Delete { name: work(), force: true })]
#[case::rename(&["session", "rename", "work", "home"], SessionAction::Rename { from: work(), to: "home".to_owned() })]
fn each_session_action_is_a_mode(#[case] args: &[&str], #[case] action: SessionAction) {
    let cli = parse_args(args).expect("the command parses");
    assert_eq!(cli.mode, CliMode::Session(action));
    assert!(!cli.json);
}

#[rstest]
#[case::after(&["session", "list", "--json"])]
#[case::before(&["session", "--json", "list"])]
fn json_is_accepted_around_the_action(#[case] args: &[&str]) {
    assert!(parse_args(args).expect("the command parses").json);
}

#[rstest]
#[case::no_action(&["session"])]
#[case::save_without_name(&["session", "save"])]
#[case::rename_without_target(&["session", "rename", "work"])]
#[case::unknown_action(&["session", "load", "work"])]
fn an_incomplete_session_command_is_a_usage_error(#[case] args: &[&str]) {
    let error = parse_args(args).expect_err("the command is incomplete");
    assert_eq!(error.message_id(), message_ids::USAGE);
}
