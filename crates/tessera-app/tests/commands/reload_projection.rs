// SPDX-License-Identifier: GPL-3.0-or-later
//! A reload projects the re-read file onto the session exactly as before the
//! projection steps were shared with the profile switch.

use tessera_app::wiring::Input;
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::session::session_with_config;

#[test]
fn a_reload_projects_the_new_layouts_and_margins() {
    let (dir, mut session) = session_with_config("window-margin-size: 4\n");
    std::fs::write(
        dir.path().join("tessera.yml"),
        "layouts:\n  - wide\n  - tall\nwindow-margin-size: 9\n",
    )
    .unwrap();

    session.handle(Input::Reload).result.expect("reload");

    assert_eq!(session.config().window_margin_size, 9);
    assert_eq!(
        session
            .state()
            .effective(session.state().command_output())
            .layout()
            .key(),
        "wide"
    );
}

#[test]
fn an_unreadable_file_leaves_the_running_configuration() {
    let (dir, mut session) = session_with_config("window-margin-size: 4\n");
    std::fs::write(dir.path().join("tessera.yml"), "layouts: [\n").unwrap();

    assert!(session.handle(Input::Reload).result.is_err());

    assert_eq!(session.config().window_margin_size, 4);
    assert_eq!(
        session
            .state()
            .effective(session.state().command_output())
            .layout()
            .key(),
        "tall"
    );
}
