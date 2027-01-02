// SPDX-License-Identifier: GPL-3.0-or-later
//! End-to-end headless CLI checks using `assert_cmd` + `predicates` against the real binary.

use std::fs;
use std::path::PathBuf;

use assert_cmd::Command;
use predicates::prelude::*;

fn tessera_cmd(temp_home: &std::path::Path) -> Command {
    let mut cmd = Command::new(tessera_app_test_support::harness::cli::cli_test_binary());
    cmd.env("HOME", temp_home)
        .env("USERPROFILE", temp_home)
        .env("LOCALAPPDATA", temp_home.join("localappdata"))
        .env("XDG_CONFIG_HOME", temp_home.join("config"))
        .env("XDG_DATA_HOME", temp_home.join("data"))
        .env("XDG_STATE_HOME", temp_home.join("state"))
        .env("XDG_RUNTIME_DIR", temp_home.join("runtime"))
        .env("APPDATA", temp_home.join("appdata"))
        .env("TESSERA_LANG", "en")
        .env("LC_ALL", "en_US.UTF-8")
        .env("LANG", "en_US.UTF-8")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("RUST_LOG")
        .env_remove("LANGUAGE")
        .env_remove("LC_MESSAGES");
    cmd
}

fn isolated_config_dir(temp_home: &std::path::Path) -> PathBuf {
    temp_home.join("config/tessera")
}

#[test]
fn version_and_help_flags_succeed_headlessly() {
    let home = tempfile::tempdir().expect("tempdir");

    tessera_cmd(home.path())
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::eq(format!("{}\n", env!("CARGO_PKG_VERSION"))))
        .stderr(predicate::str::is_empty());

    tessera_cmd(home.path())
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Usage: tessera"))
        .stderr(predicate::str::is_empty());
}

#[test]
fn unknown_flag_exits_nonzero_with_offender_on_stderr() {
    let home = tempfile::tempdir().expect("tempdir");

    tessera_cmd(home.path())
        .arg("--definitely-unknown-flag")
        .assert()
        .failure()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("--definitely-unknown-flag"));
}

#[test]
fn config_doctor_and_diff_json_report_clean_state_for_valid_config() {
    let home = tempfile::tempdir().expect("tempdir");
    let cfg_dir = isolated_config_dir(home.path());
    fs::create_dir_all(&cfg_dir).expect("create config dir");
    fs::write(cfg_dir.join("tessera.yml"), "window-max-count: 4\nworkspace-assignments:\n  - id: editor\n    workspace: current\n    monitor: {key: another-machine-output, name: Studio}\n").expect("write tessera.yml");

    let doctor_out = tessera_cmd(home.path())
        .args(["config", "doctor", "--json"])
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .get_output()
        .stdout
        .clone();
    let doctor: serde_json::Value = serde_json::from_slice(&doctor_out).expect("valid doctor JSON");
    assert_eq!(doctor["ok"], true);
    assert_eq!(doctor["diagnostics"], serde_json::json!([]));

    let diff_out = tessera_cmd(home.path())
        .args(["config", "diff", "--json"])
        .assert()
        .success()
        .stderr(predicate::str::is_empty())
        .get_output()
        .stdout
        .clone();
    let diff: serde_json::Value = serde_json::from_slice(&diff_out).expect("valid diff JSON");
    let rule = diff["differences"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["key"] == "workspace-assignments")
        .unwrap();
    assert_eq!(rule["current"][0]["workspace"], "current");
    assert_eq!(
        rule["current"][0]["monitor"],
        serde_json::json!({"key": "another-machine-output", "name": "Studio"})
    );
}

#[test]
fn config_doctor_json_exits_nonzero_on_malformed_yaml() {
    let home = tempfile::tempdir().expect("tempdir");
    let cfg_dir = isolated_config_dir(home.path());
    fs::create_dir_all(&cfg_dir).expect("create config dir");
    fs::write(cfg_dir.join("tessera.yml"), "invalid: [unclosed\n").expect("write invalid yaml");

    tessera_cmd(home.path())
        .args(["config", "doctor", "--json"])
        .assert()
        .failure()
        .stderr(predicate::str::is_empty().not());
}

#[test]
fn layout_commands_without_a_licence_are_unavailable_and_write_nothing() {
    let home = tempfile::tempdir().expect("tempdir");
    let sample = home.path().join("sample.js");
    fs::write(&sample, "function getFrameAssignments() { return {}; }\n").expect("write sample");
    let refusal = tessera_i18n::Localizer::with_locale("en").text("error-command-unavailable");

    for words in [
        vec!["layout", "new", "smoke-sample", "--json"],
        vec!["layout", "check", sample.to_str().unwrap()],
        vec!["layout", "watch", sample.to_str().unwrap()],
    ] {
        tessera_cmd(home.path())
            .args(&words)
            .assert()
            .code(1)
            .stdout(predicate::str::is_empty())
            .stderr(predicate::str::contains(refusal.as_str()));
    }
    assert!(!isolated_config_dir(home.path()).join("layouts").exists());
}

#[test]
fn the_core_build_refuses_the_profile_and_session_commands() {
    let home = tempfile::tempdir().expect("tempdir");
    let refusal = tessera_i18n::Localizer::with_locale("en").text("error-command-unavailable");

    for words in [
        vec!["profile", "status"],
        vec!["session", "list"],
        vec!["session", "restore", "work"],
    ] {
        tessera_cmd(home.path())
            .args(&words)
            .assert()
            .code(1)
            .stdout(predicate::str::is_empty())
            .stderr(predicate::str::contains(refusal.as_str()));
    }
}

#[path = "behavior_cli/sync.rs"]
mod sync;

#[test]
fn the_core_build_has_no_licence_command() {
    let home = tempfile::tempdir().expect("tempdir");
    tessera_cmd(home.path())
        .args(["license", "status"])
        .assert()
        .failure()
        .stdout(predicate::str::is_empty());
}
