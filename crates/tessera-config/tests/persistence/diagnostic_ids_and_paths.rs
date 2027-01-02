// SPDX-License-Identifier: GPL-3.0-or-later
//! Load diagnostics and errors name the right message id and the real file.

use std::fs;

use tessera_config::{ConfigError, InvalidReason, load_config, save_config};

#[test]
fn an_undecodable_binding_is_reported_with_its_id_and_its_value_as_detail() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    fs::write(&path, "command1: {mod: mod1}\n").unwrap();

    let (_, diagnostics) = load_config(&path).unwrap();

    let found: Vec<_> = diagnostics
        .iter()
        .filter(|d| d.field.as_deref() == Some("command1"))
        .collect();
    assert_eq!(found.len(), 1, "{diagnostics:?}");
    assert_eq!(found[0].code, "error-config-invalid-shortcut");
    assert_eq!(found[0].detail, r#"command1: {"mod":"mod1"}"#);
}

#[test]
fn a_floating_template_error_names_the_real_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    fs::write(&path, "floating: [{window-titles: [x]}]\n").unwrap();

    let error = load_config(&path).expect_err("a rule without identity is refused");

    assert!(
        matches!(&error, ConfigError::Invalid { path: reported, reason: InvalidReason::ExpectedIdentity, .. } if *reported == path),
        "{error:?}"
    );
}

#[test]
fn a_floating_encode_error_names_the_real_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    fs::write(
        &path,
        "floating:\n  - id: {wm_class: a}\n    extra_key: x\n",
    )
    .unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    config.floating.clear();

    let error = save_config(&path, &config).expect_err("an orphaned template is refused");

    // macOS may report `/private/var` for `/var`; compare the file name below the temp dir.
    assert!(
        matches!(&error, ConfigError::Invalid { path: reported, field, reason: InvalidReason::UnmatchedExtensionTemplate, .. }
            if reported.ends_with("tessera.yml") && field == "floating"),
        "{error:?}"
    );
}

#[test]
fn an_invalid_workspace_layout_entry_is_a_catalog_code_located_by_its_path() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    fs::write(
        &path,
        "tessera-workspace-layouts:\n  \"2\":\n    layout: tall\n    outputs:\n      DP-1: no-such-layout\n",
    )
    .unwrap();

    let (_, diagnostics) = load_config(&path).unwrap();

    let found: Vec<_> = diagnostics
        .iter()
        .filter(|d| d.field.as_deref() == Some("tessera-workspace-layouts"))
        .collect();
    assert_eq!(found.len(), 1, "{diagnostics:?}");
    assert_eq!(found[0].code, "error-config-layout-unknown");
    assert!(tessera_i18n::manifest::catalog_ids().contains(found[0].code.as_str()));
    assert_eq!(found[0].detail, "tessera-workspace-layouts[2].outputs.DP-1");
    assert_eq!(found[0].args, vec![("layout", "no-such-layout".to_owned())]);
}

#[test]
fn a_serialization_failure_has_its_own_catalog_id() {
    let error = ConfigError::Serialize {
        message: "boom".to_owned(),
    };

    assert_eq!(error.message_id().as_str(), "error-config-serialize-failed");
    assert!(tessera_i18n::manifest::catalog_ids().contains(error.message_id().as_str()));
}
