// SPDX-License-Identifier: GPL-3.0-or-later
//! The GUI executable (`tessera-gui`) takes the arguments of a GUI start only: the console
//! commands stay in `tessera`, because a process with no console has nowhere to print them.

use tessera_app::{AppError, StartupMode, gui_exe_mode, message_ids, parse_args};
use tessera_i18n::Localizer;

fn gui_exe_mode_of(arguments: &[&str]) -> Result<StartupMode, AppError> {
    gui_exe_mode(parse_args(arguments).unwrap().mode)
}

fn render(error: &AppError, locale: &str) -> String {
    error.render(&Localizer::with_locale(locale))
}

#[test]
fn a_gui_start_is_accepted() {
    assert_eq!(gui_exe_mode_of(&[]).unwrap(), StartupMode::Preferences);
    assert_eq!(
        gui_exe_mode_of(&["--preferences"]).unwrap(),
        StartupMode::Preferences
    );
    assert_eq!(
        gui_exe_mode_of(&["--autostart"]).unwrap(),
        StartupMode::Controller
    );
}

#[test]
fn a_console_command_is_refused_with_the_gui_only_message() {
    for arguments in [
        &["--help"][..],
        &["--version"],
        &["--debug-info"],
        &["service", "status"],
        &["debug", "apps"],
    ] {
        let error = gui_exe_mode_of(arguments).unwrap_err();
        assert_eq!(
            error.message_id(),
            message_ids::GUI_EXE_GUI_ONLY,
            "{arguments:?}"
        );
    }
}

#[test]
fn the_gui_only_message_is_localized() {
    let error = AppError::new(message_ids::GUI_EXE_GUI_ONLY);
    let english = render(&error, "en");
    let portuguese = render(&error, "pt-BR");
    assert_ne!(english, message_ids::GUI_EXE_GUI_ONLY.as_str());
    assert_ne!(portuguese, message_ids::GUI_EXE_GUI_ONLY.as_str());
    assert_ne!(english, portuguese);
}
