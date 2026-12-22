// SPDX-License-Identifier: GPL-3.0-or-later
//! The reference pages of the wiki, made from the action table, the key registry, the
//! catalog and the command grammar, and compared with the copies in `data/wiki/`.

use clap::CommandFactory;
use std::collections::BTreeSet;
use tessera_app::cli::CliArgs;
use tessera_app_test_support::assert_eq;

#[allow(dead_code)]
#[path = "../../build/cli_assets.rs"]
mod cli_assets;

use cli_assets::{COMMAND_HELP, OPTION_HELP, command_usages};

#[test]
fn every_command_and_option_has_a_description() {
    let grammar = CliArgs::command();
    let described = |table: &'static [(&str, &str)]| {
        for (id, text) in table {
            assert!(!text.trim().is_empty(), "{id} has no description");
        }
        let ids: BTreeSet<String> = table.iter().map(|(id, _)| (*id).to_owned()).collect();
        assert_eq!(ids.len(), table.len(), "a row is there twice");
        ids
    };
    assert_eq!(
        described(COMMAND_HELP),
        command_usages(&grammar)
            .into_iter()
            .map(|usage| usage.command)
            .collect::<BTreeSet<_>>(),
        "the rows of COMMAND_HELP are the commands of the grammar"
    );
    assert_eq!(
        described(OPTION_HELP),
        grammar
            .get_arguments()
            .filter(|option| !option.is_hide_set())
            .map(|option| option.get_id().to_string())
            .collect::<BTreeSet<_>>(),
        "the rows of OPTION_HELP are the general options of the grammar"
    );
}
