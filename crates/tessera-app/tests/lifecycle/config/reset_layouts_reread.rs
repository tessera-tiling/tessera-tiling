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
    assert!(
        !log.contains("nonesuch"),
        "the reset warning leaked the configured layout value"
    );
    assert!(
        log.contains("error-config-unknown-layout"),
        "the unknown-layout warning code was dropped"
    );
    assert!(
        log.contains("layouts"),
        "the unknown-layout warning field was dropped"
    );
    assert_eq!(
        fx.session.state().effective(None).layout(),
        LayoutId::Column
    );
}

/// The session holds a window limit that no save could write. While the file is blocked, the
/// reset answers with the error of the save, and the limit and the layout stay. Once the file
/// takes a save again, the limit reaches it: with the next reset, or with the new try of the save.
#[test]
fn a_reset_keeps_a_setting_whose_save_failed() {
    for reset in [true, false] {
        let mut fx = fixture(STARTED_WITH);
        let clock = fx.manual_clock();
        let text = std::fs::read_to_string(&fx.config).unwrap();
        block_saves(&fx.config);
        apply_change(&mut fx.session, PreferencesChange::SetWindowMaxCount(3)).unwrap_err();
        let _ = apply_change(
            &mut fx.session,
            PreferencesChange::SelectLayout(LayoutId::Wide),
        );

        let error = apply_change(&mut fx.session, PreferencesChange::ResetLayouts).unwrap_err();
        assert!(error.is_config_save(), "{error:?}");
        assert_eq!(fx.session.config().window_max_count, 3, "still blocked");
        assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Wide);

        std::fs::remove_dir(&fx.config).unwrap();
        std::fs::write(&fx.config, text).unwrap();
        if reset {
            apply_change(&mut fx.session, PreferencesChange::ResetLayouts).unwrap();
        } else {
            clock.advance(std::time::Duration::from_secs(60));
            fx.tick();
        }
        assert_eq!(fx.session.config().window_max_count, 3, "reset: {reset}");
        let (saved, _) = tessera_config::load_config(&fx.config).unwrap();
        assert_eq!(saved.window_max_count, 3, "in the file, reset: {reset}");
    }
}

/// The file can be read and never written, so a new size of a workspace is open for good, and
/// so is what Tessera notes when a monitor goes. The user has no open setting: the reset works.
#[test]
fn a_reset_works_with_a_file_that_takes_no_save() {
    use tessera_core::commands::Command;
    for unplugged in [false, true] {
        let config = format!("per-workspace-layouts: true\n{STARTED_WITH}");
        let mut fx = fixture_with(&config, Some(snapshot()));
        // Unix refuses the new file beside the old one, Windows refuses to replace the old one.
        let locked = [fx.config.clone(), fx.config.parent().unwrap().to_path_buf()]
            .map(|path| (std::fs::metadata(&path).unwrap().permissions(), path));
        let ratio = |fx: &Fixture| fx.session.state().effective(None).options.main_pane_ratio;
        let clock = fx.manual_clock();
        let started = ratio(&fx);
        for (open, path) in &locked {
            let mut closed = open.clone();
            closed.set_readonly(true);
            std::fs::set_permissions(path, closed).unwrap();
        }
        if unplugged {
            super::arrangement_saved::connect_b(&mut fx, false);
        }
        fx.handle(Input::Command(Command::ExpandMain))
            .map(drop)
            .unwrap();
        clock.advance(std::time::Duration::from_millis(500));
        fx.tick();
        let chosen = ratio(&fx);
        let failure = tessera_app::wiring::preferences_model(&fx.session)
            .debug
            .last_write_failure;
        let noted = fx
            .session
            .config()
            .extra
            .contains_key(tessera_config::TOPOLOGY_PROFILES_KEY);
        let answer = apply_change(&mut fx.session, PreferencesChange::ResetLayouts);
        for (open, path) in locked {
            std::fs::set_permissions(path, open).unwrap();
        }

        assert_ne!(chosen, started, "the size stays although the save failed");
        assert!(failure.is_some(), "the save is refused");
        assert_eq!(noted, unplugged, "the note about the monitors");
        assert!(answer.is_ok(), "unplugged: {unplugged}: {answer:?}");
        assert_eq!(ratio(&fx), started);
    }
}
