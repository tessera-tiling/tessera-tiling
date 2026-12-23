// SPDX-License-Identifier: GPL-3.0-or-later
//! "Restore layouts from the configuration" rereads the file on disk: an edit
//! made after start is followed, a refused prompt changes nothing, and a file
//! that cannot be read or parsed leaves the running state untouched.

#[allow(unused_imports)]
use crate::config::common;
use common::*;

use tessera_core::layout::LayoutId;
use tessera_ui::preferences::PreferencesChange;

const STARTED_WITH: &str = "layouts:\n  - tall\n  - wide\n";

#[test]
fn reset_follows_an_edit_made_to_the_file_after_start() {
    let mut fx = fixture(STARTED_WITH);
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);

    std::fs::write(&fx.config, "layouts:\n  - column\n  - wide\n").unwrap();
    apply_change(&mut fx.session, PreferencesChange::ResetLayouts).unwrap();

    assert_eq!(
        fx.session.state().effective(None).layout(),
        LayoutId::Column
    );
}

#[test]
fn an_invalid_file_changes_nothing_and_the_reset_reports_the_error() {
    let mut fx = fixture(STARTED_WITH);
    std::fs::write(&fx.config, "layouts: [unterminated\n").unwrap();

    assert!(apply_change(&mut fx.session, PreferencesChange::ResetLayouts).is_err());
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);
}

#[test]
fn an_unreadable_directory_at_config_path_changes_nothing_and_reports_the_error() {
    let mut fx = fixture(STARTED_WITH);
    block_saves(&fx.config);

    assert!(apply_change(&mut fx.session, PreferencesChange::ResetLayouts).is_err());
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);
}

#[test]
fn a_missing_file_uses_default_config_for_the_reset() {
    let mut fx = fixture(STARTED_WITH);
    std::fs::remove_file(&fx.config).unwrap();

    apply_change(&mut fx.session, PreferencesChange::ResetLayouts).unwrap();
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);
}

#[test]
fn a_read_warning_in_the_file_is_reported_after_the_reset() {
    let mut fx = fixture(STARTED_WITH);
    std::fs::write(&fx.config, "layouts:\n  - column\n  - nonesuch\n").unwrap();

    let (result, log) = capture_logs("warn", || {
        apply_change(&mut fx.session, PreferencesChange::ResetLayouts)
    });

    result.unwrap();
    assert!(log.contains("nonesuch"), "the warning was dropped: {log:?}");
}
