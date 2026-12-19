// SPDX-License-Identifier: GPL-3.0-or-later
//! The debug-only flags are declared exactly where the runtime parser accepts
//! them. `build.rs` fails the build when the committed completions and man page
//! differ from the clap tree, so the tree is the one place to assert it.
//!
//! `--include-unmanaged` and `--redact-window-titles` belong to the `debug`
//! subtree. Offering them under `service` advertises a command line the
//! parser rejects.

use clap::CommandFactory;
use tessera_app::{cli::CliArgs, message_ids, parse_args};

const DEBUG_FLAGS: [&str; 2] = ["include-unmanaged", "redact-window-titles"];

fn longs(command: &clap::Command) -> Vec<String> {
    command
        .get_arguments()
        .filter_map(|argument| argument.get_long().map(str::to_owned))
        .collect()
}

#[test]
fn the_clap_tree_scopes_the_debug_flags_to_the_debug_subtree() {
    let root = CliArgs::command();
    let root_flags = longs(&root);
    let subcommand = |name: &str| root.find_subcommand(name).expect("subcommand").clone();
    let debug = subcommand("debug");
    let windows = debug.find_subcommand("windows").expect("windows").clone();
    let apps = debug.find_subcommand("apps").expect("apps").clone();

    for flag in DEBUG_FLAGS {
        assert!(!root_flags.contains(&flag.to_owned()), "root offers {flag}");
        assert!(
            longs(&debug).contains(&flag.to_owned()),
            "debug lacks {flag}"
        );
        assert!(
            longs(&windows).contains(&flag.to_owned()),
            "windows lacks {flag}"
        );
        for other in ["service", "gnome-extension", "kwin-script"] {
            assert!(
                !longs(&subcommand(other)).contains(&flag.to_owned()),
                "{other} offers {flag}"
            );
        }
    }
    assert!(longs(&apps).contains(&"include-unmanaged".to_owned()));
    assert!(!longs(&apps).contains(&"redact-window-titles".to_owned()));
}

#[test]
fn the_runtime_accepts_the_debug_flags_only_where_the_completions_offer_them() {
    // The flags work on the debug subtree, at every position the parser
    // accepted them before.
    assert!(parse_args(["debug", "windows", "--include-unmanaged"]).is_ok());
    assert!(parse_args(["debug", "windows", "--redact-window-titles"]).is_ok());
    assert!(parse_args(["debug", "apps", "--include-unmanaged"]).is_ok());
    assert!(parse_args(["debug", "--include-unmanaged", "windows"]).is_ok());
    assert!(parse_args(["debug", "--include-unmanaged", "apps"]).is_ok());

    for arguments in [
        // The root declares no debug flag, so none may precede `debug`.
        &["--include-unmanaged", "debug", "windows"][..],
        &["service", "status", "--include-unmanaged"][..],
        &["service", "status", "--redact-window-titles"][..],
        &["debug", "apps", "--redact-window-titles"][..],
        &["debug", "--redact-window-titles", "apps"][..],
        &["debug", "windows", "--include-unmanaged", "--include-apps"][..],
    ] {
        let error = parse_args(arguments).expect_err(&format!("{arguments:?} must be rejected"));
        assert_eq!(
            error.message_id(),
            message_ids::USAGE,
            "{arguments:?} must be a usage error"
        );
    }
}
