// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera profile list|status|use <name>|auto` parses into its mode, with `--json`
//! accepted before and after the action.

use rstest::rstest;
use tessera_app::cli::ProfileAction;
use tessera_app::{CliMode, message_ids, parse_args};

#[rstest]
#[case::list(&["profile", "list"], ProfileAction::List)]
#[case::status(&["profile", "status"], ProfileAction::Status)]
#[case::use_name(&["profile", "use", "work"], ProfileAction::Use { name: "work".to_owned() })]
#[case::auto(&["profile", "auto"], ProfileAction::Auto)]
fn each_profile_action_is_a_mode(#[case] args: &[&str], #[case] action: ProfileAction) {
    let cli = parse_args(args).expect("the command parses");
    assert_eq!(cli.mode, CliMode::Profile(action));
    assert!(!cli.json);
}

#[rstest]
#[case::after(&["profile", "status", "--json"])]
#[case::before(&["profile", "--json", "status"])]
fn json_is_accepted_around_the_action(#[case] args: &[&str]) {
    assert!(parse_args(args).expect("the command parses").json);
}

#[rstest]
#[case::no_action(&["profile"])]
#[case::use_without_name(&["profile", "use"])]
#[case::unknown_action(&["profile", "switch"])]
fn an_incomplete_profile_command_is_a_usage_error(#[case] args: &[&str]) {
    let error = parse_args(args).expect_err("the command is incomplete");
    assert_eq!(error.message_id(), message_ids::USAGE);
}
