// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera gnome-extension`: the opt-in install/remove of the GNOME Shell extension.
//! Nothing changes without the user's consent, and the files end up byte-equal to the shipped ones.

use std::io::Cursor;
use std::os::unix::fs::PermissionsExt;

use shell_control::RecordingShell;
use tessera_app::cli::gnome_extension::{Console, execute};
use tessera_app::{CliMode, GnomeExtensionAction, message_ids, parse_args};
use tessera_backend_gnome::extension::{Installed, ShellError, extension_dir, installed_script};
use tessera_backend_gnome::integrity::{
    SHIPPED_EXTENSION_FILES, SHIPPED_EXTENSION_JS, SHIPPED_METADATA,
};
use tessera_i18n::Localizer;

use crate::shell_control::{self, inspect, install_files};

/// Runs one action; returns the result and what was printed.
fn run(
    action: GnomeExtensionAction,
    home: &std::path::Path,
    shell: &RecordingShell,
    interactive: bool,
    answer: &str,
) -> (Result<(), tessera_app::AppError>, String) {
    let localizer = Localizer::with_locale("en");
    let mut input = Cursor::new(answer.as_bytes().to_vec());
    let mut output = Vec::new();
    let result = {
        let mut console = Console {
            input: &mut input,
            output: &mut output,
            interactive,
            localizer: &localizer,
        };
        execute(action, &shell_control::extension(home, shell), &mut console)
    };
    (result, String::from_utf8(output).unwrap())
}
fn english_text(key: &str) -> String {
    Localizer::with_locale("en").text(key)
}

fn english_path_text(key: &str, home: &std::path::Path) -> String {
    Localizer::with_locale("en")
        .text_with_pairs(key, &[("path", extension_dir(home).display().to_string())])
}

const INSTALL: GnomeExtensionAction = GnomeExtensionAction::Install { yes: false };
const INSTALL_YES: GnomeExtensionAction = GnomeExtensionAction::Install { yes: true };
const REMOVE_YES: GnomeExtensionAction = GnomeExtensionAction::Remove { yes: true };

#[test]
fn install_with_consent_writes_the_shipped_files_and_asks_gnome_to_enable() {
    let home = tempfile::tempdir().unwrap();
    let shell = RecordingShell::default();
    let (result, out) = run(INSTALL_YES, home.path(), &shell, false, "");
    result.unwrap();
    let dir = extension_dir(home.path());
    assert_eq!(
        std::fs::read(dir.join("extension.js")).unwrap(),
        SHIPPED_EXTENSION_JS
    );
    assert_eq!(
        std::fs::read(dir.join("metadata.json")).unwrap(),
        SHIPPED_METADATA
    );
    assert_eq!(
        std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
        0o755
    );
    assert_eq!(
        std::fs::metadata(installed_script(home.path()))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o644
    );
    assert_eq!(inspect(home.path()), Installed::Current);
    assert_eq!(shell.calls(), ["enable"]);
    assert!(
        out.contains(&english_text("cli-gnome-ext-next-login")),
        "{out}"
    );
    // No leftover temporary file.
    let names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    // Every shipped file and `peers.json`, nothing else.
    assert_eq!(names.len(), SHIPPED_EXTENSION_FILES.len() + 1, "{names:?}");
}

#[test]
fn without_a_terminal_or_yes_nothing_is_installed() {
    let home = tempfile::tempdir().unwrap();
    let shell = RecordingShell::default();
    let (result, _) = run(INSTALL, home.path(), &shell, false, "y\n");
    let error = result.unwrap_err();
    assert_eq!(
        error.message_id(),
        message_ids::GNOME_EXTENSION_NEEDS_CONSENT
    );
    assert_eq!(inspect(home.path()), Installed::Absent);
    assert!(shell.calls().is_empty());
}

#[test]
fn the_prompt_changes_nothing_unless_the_answer_is_yes() {
    let home = tempfile::tempdir().unwrap();
    for answer in ["n\n", "\n", "maybe\n", ""] {
        let shell = RecordingShell::default();
        let (result, out) = run(INSTALL, home.path(), &shell, true, answer);
        result.unwrap();
        assert!(
            out.contains(&english_text("cli-gnome-ext-declined")),
            "{answer:?}: {out}"
        );
        assert_eq!(inspect(home.path()), Installed::Absent, "{answer:?}");
        assert!(shell.calls().is_empty());
    }
    let shell = RecordingShell::default();
    let (result, out) = run(INSTALL, home.path(), &shell, true, "YES\n");
    result.unwrap();
    assert!(
        out.contains(&english_path_text(
            "cli-gnome-ext-consent-install",
            home.path()
        )),
        "the question is shown: {out}"
    );
    assert_eq!(inspect(home.path()), Installed::Current);
}

#[test]
fn a_shell_that_does_not_know_the_extension_yet_is_reported_not_hidden() {
    let home = tempfile::tempdir().unwrap();
    let shell = RecordingShell {
        enable_error: Some("Extension does not exist"),
        ..RecordingShell::default()
    };
    let (result, out) = run(INSTALL_YES, home.path(), &shell, false, "");
    result.unwrap();
    let detail = ShellError::Failed {
        program: "gnome-extensions",
        output: "Extension does not exist".to_owned(),
    }
    .to_string();
    let enable_pending = Localizer::with_locale("en").text_with_pairs(
        "cli-gnome-ext-enable-pending",
        &[
            ("detail", detail),
            (
                "uuid",
                tessera_backend_gnome::protocol::EXTENSION_UUID.to_owned(),
            ),
        ],
    );
    assert!(out.contains(&enable_pending), "{out}");
    assert!(
        !out.contains(&english_text("cli-gnome-ext-enabled")),
        "{out}"
    );
    assert!(out.contains("Extension does not exist"), "{out}");
    assert!(out.contains(tessera_backend_gnome::protocol::EXTENSION_UUID));
    assert_eq!(inspect(home.path()), Installed::Current);
}

/// `gnome-extensions enable` changes nothing while all extensions are off, so nobody is sent there.
#[test]
fn an_install_while_all_extensions_are_off_names_the_switch_and_no_command() {
    let home = tempfile::tempdir().unwrap();
    let shell = RecordingShell {
        all_off: true,
        ..RecordingShell::default()
    };
    let (result, out) = run(INSTALL_YES, home.path(), &shell, false, "");
    result.unwrap();
    assert!(
        out.contains(&english_text("ui-integration-result-all-off")),
        "{out}"
    );
    assert!(!out.contains("gnome-extensions enable"), "{out}");
}

#[test]
fn a_cleanup_step_that_never_settles_is_worded_by_the_catalog_not_by_the_tool_error() {
    let home = tempfile::tempdir().unwrap();
    install_files(home.path()).unwrap();
    let shell = RecordingShell {
        forget_unsettled: true,
        ..RecordingShell::default()
    };
    let localizer = Localizer::with_locale("pt-BR");
    let mut output = Vec::new();
    {
        let mut console = Console {
            input: &mut Cursor::new(Vec::new()),
            output: &mut output,
            interactive: false,
            localizer: &localizer,
        };
        execute(
            REMOVE_YES,
            &shell_control::extension(home.path(), &shell),
            &mut console,
        )
        .unwrap();
    }
    let out = String::from_utf8(output).unwrap();
    let detail = ShellError::NotSettled {
        uuid: tessera_backend_gnome::protocol::EXTENSION_UUID,
        attempts: 40,
    }
    .to_string();
    let expected = Localizer::with_locale("pt-BR")
        .text_with_pairs("cli-gnome-ext-cleanup-warning", &[("detail", detail)]);
    assert!(out.contains(&expected), "{out}");
    assert!(
        out.contains(tessera_backend_gnome::protocol::EXTENSION_UUID),
        "{out}"
    );
    assert!(!out.contains("still names"), "{out}");
}

/// Every shell failure reads as its message id first and then its data: the words
/// are the catalog's to translate, never the tool's.
#[test]
fn shell_error_maps_to_message_id() {
    let cases = [
        (
            ShellError::Spawn {
                program: "gnome-extensions",
                reason: "no such file".to_owned(),
            },
            "error-app-shell-spawn: gnome-extensions: no such file",
        ),
        (
            ShellError::Failed {
                program: "gsettings",
                output: "denied".to_owned(),
            },
            "error-app-shell-failed: gsettings: denied",
        ),
        (
            ShellError::UnexpectedValue("nonsense".to_owned()),
            "error-app-shell-unexpected-value: nonsense",
        ),
        (
            ShellError::NotSettled {
                uuid: "some-uuid",
                attempts: 3,
            },
            "error-app-shell-not-settled: some-uuid: 3",
        ),
    ];
    for (error, expected) in cases {
        let text = error.to_string();
        assert_eq!(text, expected, "{text}");
        let id = text.split(": ").next().expect("the id comes first");
        assert!(id.starts_with("error-"), "{text}");
        assert!(
            id.bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'),
            "{text}"
        );
    }
}

#[test]
fn install_replaces_a_drifted_copy_and_status_tells_the_two_apart() {
    let home = tempfile::tempdir().unwrap();
    let (result, out) = run(
        GnomeExtensionAction::Status,
        home.path(),
        &RecordingShell::default(),
        false,
        "",
    );
    result.unwrap();
    assert!(
        out.contains(&english_path_text(
            "cli-gnome-ext-not-installed",
            home.path()
        )),
        "{out}"
    );

    let dir = extension_dir(home.path());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("extension.js"), b"// edited").unwrap();
    assert_eq!(inspect(home.path()), Installed::Drifted);
    let (_, out) = run(
        GnomeExtensionAction::Status,
        home.path(),
        &RecordingShell::default(),
        false,
        "",
    );
    assert!(
        out.contains(&english_path_text(
            "cli-gnome-ext-status-drifted",
            home.path()
        )),
        "{out}"
    );

    run(
        INSTALL_YES,
        home.path(),
        &RecordingShell::default(),
        false,
        "",
    )
    .0
    .unwrap();
    assert_eq!(inspect(home.path()), Installed::Current);
    let (_, out) = run(
        GnomeExtensionAction::Status,
        home.path(),
        &RecordingShell::default(),
        false,
        "",
    );
    assert!(
        out.contains(&english_path_text(
            "cli-gnome-ext-status-current",
            home.path()
        )),
        "{out}"
    );
}

#[test]
fn remove_disables_deletes_and_forgets_without_residue() {
    let home = tempfile::tempdir().unwrap();
    run(
        INSTALL_YES,
        home.path(),
        &RecordingShell::default(),
        false,
        "",
    )
    .0
    .unwrap();
    let shell = RecordingShell::default();
    let (result, out) = run(REMOVE_YES, home.path(), &shell, false, "");
    result.unwrap();
    assert!(!extension_dir(home.path()).exists());
    assert_eq!(shell.calls(), ["disable", "forget"]);
    assert!(
        out.contains(&english_path_text("cli-gnome-ext-removed", home.path())),
        "{out}"
    );
    // Nothing else of the extensions tree is left behind by Tessera.
    let extensions = home.path().join("gnome-shell/extensions");
    assert_eq!(std::fs::read_dir(extensions).unwrap().count(), 0);
}

#[test]
fn remove_leaves_a_sibling_extension_directory_alone() {
    let home = tempfile::tempdir().unwrap();
    let sibling = home.path().join("gnome-shell/extensions/other@example.org");
    std::fs::create_dir_all(&sibling).unwrap();
    std::fs::write(sibling.join("extension.js"), "// not ours").unwrap();
    run(
        INSTALL_YES,
        home.path(),
        &RecordingShell::default(),
        false,
        "",
    )
    .0
    .unwrap();
    run(
        REMOVE_YES,
        home.path(),
        &RecordingShell::default(),
        false,
        "",
    )
    .0
    .unwrap();
    assert!(!extension_dir(home.path()).exists());
    assert_eq!(
        std::fs::read_to_string(sibling.join("extension.js")).unwrap(),
        "// not ours"
    );
}

#[test]
fn remove_asks_first_and_an_absent_extension_needs_no_consent() {
    let home = tempfile::tempdir().unwrap();
    let shell = RecordingShell::default();
    let (result, out) = run(
        GnomeExtensionAction::Remove { yes: false },
        home.path(),
        &shell,
        false,
        "",
    );
    result.unwrap();
    assert!(
        out.contains(&english_path_text(
            "cli-gnome-ext-not-installed",
            home.path()
        )),
        "{out}"
    );
    assert!(shell.calls().is_empty());

    run(
        INSTALL_YES,
        home.path(),
        &RecordingShell::default(),
        false,
        "",
    )
    .0
    .unwrap();
    let (result, _) = run(
        GnomeExtensionAction::Remove { yes: false },
        home.path(),
        &shell,
        false,
        "y\n",
    );
    assert_eq!(
        result.unwrap_err().message_id(),
        message_ids::GNOME_EXTENSION_NEEDS_CONSENT
    );
    assert_eq!(inspect(home.path()), Installed::Current);
    let (result, _) = run(
        GnomeExtensionAction::Remove { yes: false },
        home.path(),
        &shell,
        true,
        "n\n",
    );
    result.unwrap();
    assert_eq!(inspect(home.path()), Installed::Current);
}

#[test]
fn every_message_renders_in_every_locale_without_falling_back_or_leaking_placeholders() {
    let keys = [
        "cli-gnome-ext-consent-install",
        "cli-gnome-ext-consent-remove",
        "cli-gnome-ext-declined",
        "cli-gnome-ext-installed",
        "cli-gnome-ext-enabled",
        "cli-gnome-ext-enable-pending",
        "cli-gnome-ext-removed",
        "cli-gnome-ext-not-installed",
        "cli-gnome-ext-status-current",
        "cli-gnome-ext-status-drifted",
        "cli-gnome-ext-status-unreadable",
        "cli-gnome-ext-cleanup-warning",
        "error-app-gnome-extension-needs-consent",
        "error-app-gnome-extension-failed",
        "error-app-unavailable-gnome-extension",
    ];
    let pairs = [
        ("path", "/p".to_owned()),
        ("detail", "D".to_owned()),
        ("uuid", "U".to_owned()),
    ];
    let english = Localizer::with_locale("en");
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for key in keys {
            let text = localizer.text_with_pairs(key, &pairs);
            assert_ne!(text, key, "{locale}: {key} is missing");
            assert!(
                !text.contains("{ $") && !text.contains("{$"),
                "{locale} {key}: {text}"
            );
            if locale != "en" {
                assert_ne!(
                    text,
                    english.text_with_pairs(key, &pairs),
                    "{locale}: {key} is untranslated"
                );
            }
        }
        let help = localizer.text("cli-help");
        assert!(
            help.contains("gnome-extension install|remove [--yes]"),
            "{locale}"
        );
        assert!(help.contains("gnome-extension status"), "{locale}");
    }
    // The absent-extension refusal tells the user what to do.
    assert!(
        english
            .text("error-app-unavailable-gnome-extension")
            .contains("tessera gnome-extension install")
    );
}

#[test]
fn the_command_line_grammar_accepts_the_actions_and_refuses_strays() {
    assert_eq!(
        parse_args(["gnome-extension", "install", "--yes"]).unwrap(),
        CliMode::GnomeExtension(GnomeExtensionAction::Install { yes: true })
    );
    assert_eq!(
        parse_args(["gnome-extension", "remove"]).unwrap(),
        CliMode::GnomeExtension(GnomeExtensionAction::Remove { yes: false })
    );
    assert_eq!(
        parse_args(["gnome-extension", "status"]).unwrap(),
        CliMode::GnomeExtension(GnomeExtensionAction::Status)
    );
    assert!(parse_args(["gnome-extension"]).is_err());
    assert!(parse_args(["gnome-extension", "status", "--yes"]).is_err());
    assert!(parse_args(["gnome-extension", "status", "--preferences"]).is_err());
    assert!(parse_args(["gnome-extension", "status", "--json"]).is_err());
    assert!(parse_args(["--yes"]).is_err());
}

#[test]
fn gnome_extension_current_and_known_is_enabled_now() {
    let home = tempfile::tempdir().unwrap();
    let shell = RecordingShell::default();
    run(INSTALL_YES, home.path(), &shell, false, "").0.unwrap();
    let (result, out) = run(INSTALL_YES, home.path(), &shell, false, "");
    result.unwrap();
    assert!(
        out.contains(&english_text("cli-gnome-ext-enabled")),
        "{out}"
    );
}
