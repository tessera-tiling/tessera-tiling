// SPDX-License-Identifier: Elastic-2.0
//! The official `tessera` keeps the command line of the core build and carries the Pro
//! licence and custom-layout commands.

use std::process::{Command, Output};

fn tessera(home: &std::path::Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tessera-official"))
        .args(arguments)
        .env_clear()
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_RUNTIME_DIR", home.join("runtime"))
        // Windows keeps the licence key under LOCALAPPDATA, which every real session sets.
        .env("LOCALAPPDATA", home.join("local"))
        .env("APPDATA", home.join("roaming"))
        .env("USERPROFILE", home)
        .env("TESSERA_LANG", "en")
        .output()
        .expect("launch the official tessera")
}

#[test]
fn version_is_the_core_version() {
    let home = tempfile::tempdir().expect("temporary home");
    let output = tessera(home.path(), &["--version"]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).expect("UTF-8 output"),
        format!("{}\n", tessera_app::VERSION)
    );
}

#[test]
fn help_lists_the_core_and_pro_commands() {
    let home = tempfile::tempdir().expect("temporary home");
    let output = tessera(home.path(), &["--help"]);
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).expect("UTF-8 output");
    assert!(help.contains("tessera "));
    assert!(!help.contains("tessera-official"));
    for line in [
        "layout suggest [--output <key>] [--apply]",
        "do <action>",
        "license activate <file>|-",
        "license status|deactivate|remove",
        "layout new <slug>",
        "layout check|watch <file>",
        "mcp",
        "profile list|status|use <name>|auto",
        "session list|show <name>",
        "session save|restore|delete <name>",
        "session rename <old> <new>",
        "sync status|disable|now",
        "sync set-folder <path>",
        "sync resolve <key> --take local|remote",
    ] {
        assert!(
            help.lines().any(|listed| listed == format!("  {line}")),
            "{line}: {help}"
        );
    }
}

#[test]
fn licence_status_without_a_key_reports_pro_inactive() {
    let home = tempfile::tempdir().expect("temporary home");
    let output = tessera(home.path(), &["license", "status"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let status = String::from_utf8(output.stdout).expect("UTF-8 output");
    assert!(status.starts_with("Tessera Pro: not active"), "{status}");
}

#[test]
fn licence_commands_take_the_global_flags_before_and_after_them() {
    for arguments in [
        ["--log", "license", "status"],
        ["-v", "license", "status"],
        ["--verbose", "license", "status"],
        ["license", "status", "--log"],
        ["license", "-v", "status"],
    ] {
        let home = tempfile::tempdir().expect("temporary home");
        let output = tessera(home.path(), &arguments);
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        let status = String::from_utf8(output.stdout).expect("UTF-8 output");
        assert!(
            status.starts_with("Tessera Pro: not active"),
            "{arguments:?}: {status}"
        );
    }
}

#[test]
fn a_help_request_after_a_licence_command_prints_the_help() {
    let home = tempfile::tempdir().expect("temporary home");
    let output = tessera(home.path(), &["--log", "license", "status", "--help"]);
    assert!(output.status.success(), "{output:?}");
    let help = String::from_utf8(output.stdout).expect("UTF-8 output");
    assert!(help.contains("license activate"), "{help}");
}

/// Where the official build reads the licence key under `home`.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn license_file(home: &std::path::Path) -> std::path::PathBuf {
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support/Tessera/license.key")
    } else {
        home.join("state/tessera/license.key")
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
/// Asserts `output` failed with `status`, wrote nothing to standard output and named `id`.
fn assert_refused(output: &Output, status: i32, id: &str) {
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    let refusal = tessera_i18n::Localizer::with_locale("en").text(id);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(refusal.as_str()),
        "{output:?}"
    );
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn licence_status_without_a_key_names_the_file_it_reads() {
    tessera_pro::i18n::register();
    let home = tempfile::tempdir().expect("temporary home");
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("status", "free");
    args.set("path", license_file(home.path()).display().to_string());
    let line = tessera_i18n::Localizer::with_locale("en").text_with("cli-license-status", &args);
    let output = tessera(home.path(), &["license", "status"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).expect("UTF-8 output"),
        format!("{line}\n")
    );
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_key_from_an_untrusted_signer_is_refused_and_not_stored() {
    tessera_pro::i18n::register();
    use std::io::Write;
    // Signed with the published test key, which no production build trusts.
    const TEST_SIGNED: &str = "tessera.eyJ2IjoyLCJraWQiOiJ0ZXN0MSIsImlkIjoibGljLXRlc3QiLCJuYW1lIjoiVmVjdG9yIE5hbWUiLCJpYXQiOjE3OTkwMDAwMDAsImVudCI6WyJwcm8iXSwic3JjIjoic3RyaXBlIn0.xB9XMvWXKDbGPXLM0FJIX4pyxAo6FRFetDa9Q7f0cBFno4Kng02SCmr-yH-W3OapktPBtHPaXoRc5OcK197wCA";
    let home = tempfile::tempdir().expect("temporary home");
    let mut child = Command::new(env!("CARGO_BIN_EXE_tessera-official"))
        .args(["license", "activate", "-"])
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_STATE_HOME", home.path().join("state"))
        .env("XDG_RUNTIME_DIR", home.path().join("runtime"))
        .env("TESSERA_LANG", "en")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("launch the official tessera");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(TEST_SIGNED.as_bytes())
        .expect("write the key");
    let output = child.wait_with_output().expect("wait");
    assert_refused(&output, 1, "error-license-unknown-key-id");
    assert!(!license_file(home.path()).exists());
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn layout_commands_without_pro_exit_with_status_four() {
    let home = tempfile::tempdir().expect("temporary home");
    let sample = home.path().join("sample.js");
    std::fs::write(
        &sample,
        "function layout() { return { getFrameAssignments: function () { return {}; } }; }\n",
    )
    .expect("sample");
    for words in [
        vec!["layout", "new", "smoke-sample", "--json"],
        vec!["layout", "check", sample.to_str().unwrap()],
        vec!["layout", "watch", sample.to_str().unwrap()],
    ] {
        assert_refused(&tessera(home.path(), &words), 4, "error-pro-required");
    }
    assert!(!home.path().join("config/tessera/layouts").exists());
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn sync_commands_that_write_without_pro_exit_with_status_four() {
    let home = tempfile::tempdir().expect("temporary home");
    let folder = home.path().join("Sync");
    std::fs::create_dir_all(&folder).expect("folder");
    for words in [
        vec!["sync", "set-folder", folder.to_str().unwrap()],
        vec!["sync", "now"],
        vec!["sync", "resolve", "focus-follows-mouse", "--take", "remote"],
    ] {
        assert_refused(&tessera(home.path(), &words), 4, "error-pro-required");
    }
    assert_eq!(std::fs::read_dir(&folder).expect("folder").count(), 0);
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn layout_new_and_check_parse_the_core_grammar_before_the_licence() {
    for words in [vec!["layout", "new"], vec!["layout", "check"]] {
        let home = tempfile::tempdir().expect("temporary home");
        let output = tessera(home.path(), &words);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let refusal = tessera_i18n::Localizer::with_locale("en").text("error-pro-required");
        assert!(
            !String::from_utf8_lossy(&output.stderr).contains(refusal.as_str()),
            "{output:?}"
        );
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn layout_commands_take_the_global_flags_and_json_and_stay_behind_pro() {
    let home = tempfile::tempdir().expect("temporary home");
    let sample = home.path().join("sample.js");
    std::fs::write(
        &sample,
        "function layout() { return { getFrameAssignments: function () { return {}; } }; }\n",
    )
    .expect("sample");
    for words in [
        vec!["--log", "layout", "new", "grid"],
        vec!["layout", "new", "grid", "--json", "-v"],
        vec!["layout", "check", sample.to_str().unwrap(), "--json"],
        vec!["--json", "layout", "new", "grid"],
        vec!["-v", "--json", "layout", "check", sample.to_str().unwrap()],
        vec![
            "--json",
            "--log",
            "layout",
            "watch",
            sample.to_str().unwrap(),
        ],
    ] {
        assert_refused(&tessera(home.path(), &words), 4, "error-pro-required");
    }
    assert!(!home.path().join("config/tessera/layouts").exists());
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn layout_suggest_is_free_and_asks_the_daemon() {
    let home = tempfile::tempdir().expect("temporary home");
    let output = tessera(home.path(), &["layout", "suggest"]);
    // No daemon runs: the command fails reaching it, never with the Pro refusal.
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let refusal = tessera_i18n::Localizer::with_locale("en").text("error-pro-required");
    assert!(
        !String::from_utf8_lossy(&output.stderr).contains(refusal.as_str()),
        "{output:?}"
    );
}

#[test]
fn official_build_keeps_the_installed_command_in_the_manual() {
    let manual = include_str!("../../../tessera-app/data/tessera.1");
    assert!(manual.contains("tessera"));
    assert!(!manual.contains("tessera-official"));
    assert!(!manual.contains(r"tessera\-official"));
}

#[test]
fn gui_is_built_beside_the_official_command() {
    let cli = std::path::Path::new(env!("CARGO_BIN_EXE_tessera-official"));
    let gui = cli.with_file_name(format!(
        "tessera-official-gui{}",
        std::env::consts::EXE_SUFFIX
    ));
    assert_eq!(
        gui,
        std::path::Path::new(env!("CARGO_BIN_EXE_tessera-official-gui"))
    );
}

#[cfg(target_os = "macos")]
#[test]
fn the_official_programs_never_ask_for_screen_recording() {
    use tessera_app_test_support::harness::imports::assert_never_asks_for_screen_recording;
    for program in [
        env!("CARGO_BIN_EXE_tessera-official"),
        env!("CARGO_BIN_EXE_tessera-official-gui"),
    ] {
        assert_never_asks_for_screen_recording(std::path::Path::new(program));
    }
}
