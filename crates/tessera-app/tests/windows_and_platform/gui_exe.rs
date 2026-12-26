// SPDX-License-Identifier: GPL-3.0-or-later
//! The GUI executable (`tessera-gui`) takes the arguments of a GUI start only: the console
//! commands stay in `tessera`, because a process with no console has nowhere to print them.

use tessera_app::platform::user_arguments;
use tessera_app::{AppError, StartupMode, gui_exe_mode, message_ids, parse_args};
use tessera_i18n::Localizer;
use tessera_ui::Platform;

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

/// The command line of a press on a notice whose Tessera quit: the Windows App SDK 2.4 registers
/// the first word (`AppNotificationUtility.cpp`) and COM adds the second.
const NOTICE_ACTIVATION: [&str; 2] = ["----AppNotificationActivated:", "-Embedding"];

#[test]
fn a_press_on_a_notice_after_tessera_quit_opens_it() {
    let words = user_arguments(
        Some(Platform::Windows),
        NOTICE_ACTIVATION.map(str::to_owned),
    );
    let mode = gui_exe_mode(parse_args(words).expect("no usage error").mode);
    assert_eq!(mode.unwrap(), StartupMode::Preferences);
}

#[test]
fn an_unknown_word_of_the_user_is_still_refused() {
    let refused = |platform, words: &[&str]| {
        parse_args(user_arguments(
            Some(platform),
            words.iter().map(ToString::to_string),
        ))
        .is_err()
    };
    assert!(refused(Platform::Windows, &["-Embedding"]));
    assert!(refused(Platform::Windows, &["--nope"]));
    assert!(refused(
        Platform::Windows,
        &["--autostart", NOTICE_ACTIVATION[0]]
    ));
    assert!(refused(Platform::Linux, &NOTICE_ACTIVATION));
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

#[test]
fn notice_activation_requires_the_complete_windows_command() {
    let [marker, embedding] = NOTICE_ACTIVATION;
    for words in [
        vec![marker],
        vec![embedding, marker],
        vec![marker, "-embedding"],
        vec![marker, "--nope"],
        vec![marker, embedding, "--nope"],
        vec![marker, embedding, "--autostart"],
    ] {
        let args = user_arguments(
            Some(Platform::Windows),
            words.iter().map(ToString::to_string),
        );
        assert_eq!(args, words);
        assert!(parse_args(args).is_err(), "accepted {words:?}");
    }
}
