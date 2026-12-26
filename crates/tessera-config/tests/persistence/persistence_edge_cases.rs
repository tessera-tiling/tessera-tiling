// SPDX-License-Identifier: GPL-3.0-or-later
//! Edge cases of atomic configuration persistence in `tessera-config`:
//! nested parent directories, the text a save reports after a failed
//! directory flush, repeated save/load cycles keeping unknown keys, saving
//! through (dangling) symlinks, mode preservation, three-way merges and the
//! size limit on load.
//!
//! Saves that fail and leave the disk untouched live in `save_failures.rs`;
//! comment and unknown-key round trips in `yaml_roundtrip_and_unknown_keys.rs`.

use std::fs;
use std::io;

use crate::support::TempDir;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use tessera_config::{AppConfig, ConfigError, RawValue, load_config, save_config};
use tessera_core::layout::LayoutId;
use tessera_settings::FloatingBundle;

#[test]
fn save_creates_deeply_nested_parent_directories_automatically() {
    let temp = TempDir::new("nested-parents");
    let nested_target = temp
        .join("alpha")
        .join("beta")
        .join("gamma")
        .join("config.yml");

    assert!(!nested_target.parent().unwrap().exists());

    let config = AppConfig {
        layouts: vec![LayoutId::Tall, LayoutId::Wide],
        window_margins: true,
        window_margin_size: 14,
        ..AppConfig::default()
    };

    save_config(&nested_target, &config).expect("save should create missing parent directories");

    assert!(nested_target.exists());
    let (reloaded, diagnostics) =
        load_config(&nested_target).expect("reloaded nested configuration");
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
    assert_eq!(reloaded, config);

    // Verify parent directory contains only the saved file and no temporary leftovers.
    let parent_dir = nested_target.parent().unwrap();
    let entries: Vec<String> = fs::read_dir(parent_dir)
        .expect("read parent directory")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(entries, vec!["config.yml".to_owned()]);
}

/// A failure in the directory flush that follows the rename is not a failed
/// save: the new text is already in the file, so the error carries that text
/// for the caller to adopt instead of reverting to what the file held before.
#[test]
fn a_failed_directory_flush_after_the_rename_reports_the_written_text() {
    use tessera_config::persistence::{SaveRequest, save_with};

    let temp = TempDir::new("unsynced");
    let path = temp.join("tessera.yml");
    let fail = |_: &Path| -> io::Result<()> { Err(io::Error::other("fsync failed")) };

    let error = save_with(&path, &AppConfig::default(), &SaveRequest::new(None, &fail))
        .expect_err("the directory flush fails");

    assert!(
        matches!(error, ConfigError::SavedUnsynced { .. }),
        "{error:?}"
    );
    assert_eq!(error.message_id().as_str(), "error-config-saved-unsynced");
    let on_disk = fs::read_to_string(&path).expect("the rename already happened");
    assert_eq!(error.written_text(), Some(on_disk.as_str()));
}

#[test]
fn unknown_keys_and_layouts_survive_repeated_save_load_cycles() {
    let temp = TempDir::new("repeated-cycles");
    let target = temp.join("config.yml");

    let raw_initial_yaml = r#"
layouts:
  - tall
  - unknown-layout-alpha
  - wide
  - unknown-layout-beta
  - column
window-margins: true
window-margin-size: 8
floating:
  - id: org.mozilla.firefox
    window-titles:
      - "Library"
mod1:
  - option
  - shift
cycle-layout:
  mod: mod1
  key: space
window-max-count: 10
ratio-precision: 0.125
enable-custom-features: true
legacy-null-option: null
nested-custom-config:
  level1:
    flag: false
    items:
      - 1
      - 2
"#;

    fs::write(&target, raw_initial_yaml.trim_start()).expect("write initial YAML");

    // Initial load: verify decoding and unknown key capture.
    let (mut config, diagnostics) = load_config(&target).expect("initial load");

    assert_eq!(
        config.layouts,
        vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Column]
    );
    assert_eq!(
        config.unknown_layouts,
        vec![
            "unknown-layout-alpha".to_owned(),
            "unknown-layout-beta".to_owned()
        ]
    );

    let initial_unknown_layouts = config.unknown_layouts.clone();
    let initial_extra = config.extra.clone();

    // Verify presence of all extra keys.
    assert_eq!(config.window_max_count, 10);
    assert!(!config.extra.contains_key("window-max-count"));
    assert_eq!(
        config.extra.get("ratio-precision"),
        Some(&RawValue::Float(0.125))
    );
    assert_eq!(
        config.extra.get("enable-custom-features"),
        Some(&RawValue::Bool(true))
    );
    assert_eq!(
        config.extra.get("legacy-null-option"),
        Some(&RawValue::Null)
    );
    assert_eq!(
        config.extra.get("mod1"),
        Some(&RawValue::Sequence(vec![
            RawValue::String("option".to_owned()),
            RawValue::String("shift".to_owned()),
        ]))
    );

    let initial_diag_count = diagnostics.len();
    assert_eq!(initial_diag_count, 6); // Two unknown layouts and four extension keys.

    // Cycle 1: Mutate margin settings, save and reload.
    config.window_margin_size = 18;
    config.smart_window_margins = true;
    save_config(&target, &config).expect("cycle 1 save");

    let (mut reloaded_1, diags_1) = load_config(&target).expect("cycle 1 reload");
    assert_eq!(reloaded_1.window_margin_size, 18);
    assert!(reloaded_1.smart_window_margins);
    assert_eq!(reloaded_1.unknown_layouts, initial_unknown_layouts);
    assert_eq!(reloaded_1.extra, initial_extra);
    assert_eq!(diags_1.len(), initial_diag_count);

    // Cycle 2: Reorder known layouts, mutate screen padding, save and reload.
    reloaded_1.layouts = vec![LayoutId::Column, LayoutId::Tall];
    reloaded_1.screen_padding_top = 25;
    reloaded_1.screen_padding_left = 10;
    save_config(&target, &reloaded_1).expect("cycle 2 save");

    let (mut reloaded_2, diags_2) = load_config(&target).expect("cycle 2 reload");
    assert_eq!(reloaded_2.layouts, vec![LayoutId::Column, LayoutId::Tall]);
    assert_eq!(reloaded_2.screen_padding_top, 25);
    assert_eq!(reloaded_2.screen_padding_left, 10);
    assert_eq!(reloaded_2.unknown_layouts, initial_unknown_layouts);
    assert_eq!(reloaded_2.extra, initial_extra);
    assert_eq!(diags_2.len(), initial_diag_count);

    // Cycle 3: Add a floating window rule, save and reload.
    reloaded_2.floating.push(FloatingBundle {
        bundle_id: "com.example.editor".to_owned(),
        window_titles: vec!["Find".to_owned()],
        enabled: true,
        open_in_main: false,
        open_fullscreen: false,
        sticky: false,
        float_placement: None,
    });
    save_config(&target, &reloaded_2).expect("cycle 3 save");

    let (reloaded_3, diags_3) = load_config(&target).expect("cycle 3 reload");
    assert_eq!(reloaded_3.floating.len(), 2);
    assert_eq!(reloaded_3.unknown_layouts, initial_unknown_layouts);
    assert_eq!(reloaded_3.extra, initial_extra);
    assert_eq!(diags_3.len(), initial_diag_count);

    // Cycle 4: Save unmodified and reload.
    save_config(&target, &reloaded_3).expect("cycle 4 save");

    let (reloaded_4, diags_4) = load_config(&target).expect("cycle 4 reload");
    assert_eq!(reloaded_4, reloaded_3);
    assert_eq!(reloaded_4.unknown_layouts, initial_unknown_layouts);
    assert_eq!(reloaded_4.extra, initial_extra);
    assert_eq!(diags_4.len(), initial_diag_count);
}

/// A configuration kept in a dotfiles tree and linked into place (stow,
/// chezmoi) stays a link: the save replaces the file the link points to.
#[cfg(unix)]
#[test]
fn saving_through_a_symlink_keeps_the_link_and_updates_its_target() {
    let temp = TempDir::new("symlink");
    let dotfiles = temp.join("dotfiles");
    fs::create_dir_all(&dotfiles).expect("create the dotfiles directory");
    let target = dotfiles.join("tessera.yml");
    fs::write(&target, "window-max-count: 1\n").expect("write the linked file");
    let config_dir = temp.join("config");
    fs::create_dir_all(&config_dir).expect("create the configuration directory");
    let link = config_dir.join("tessera.yml");
    std::os::unix::fs::symlink("../dotfiles/tessera.yml", &link).expect("link the file");

    let config = AppConfig {
        window_max_count: 4,
        ..AppConfig::default()
    };
    save_config(&link, &config).expect("save through the link");

    assert!(
        fs::symlink_metadata(&link)
            .expect("the link is still there")
            .file_type()
            .is_symlink(),
        "the save replaced the link with a regular file"
    );
    assert_eq!(
        load_config(&target)
            .expect("read the target")
            .0
            .window_max_count,
        4
    );
    assert_eq!(
        fs::read_dir(&config_dir)
            .expect("list the configuration directory")
            .count(),
        1,
        "the save left a file beside the link"
    );
}

/// A link whose target does not exist yet (moved, or not created) is still a
/// managed link: the save creates the target and leaves the link in place.
#[cfg(unix)]
#[test]
fn saving_through_a_dangling_symlink_creates_its_target_and_keeps_the_link() {
    let temp = TempDir::new("dangling");
    let config_dir = temp.join("config");
    fs::create_dir_all(&config_dir).expect("create the configuration directory");
    let link = config_dir.join("tessera.yml");
    std::os::unix::fs::symlink("../dotfiles/tessera.yml", &link).expect("link the file");
    let target = temp.join("dotfiles").join("tessera.yml");
    fs::create_dir_all(target.parent().unwrap()).expect("create the dotfiles directory");

    save_config(&link, &AppConfig::default()).expect("save through the dangling link");

    assert!(
        fs::symlink_metadata(&link)
            .expect("the link is still there")
            .file_type()
            .is_symlink(),
        "the save replaced the dangling link with a regular file"
    );
    assert!(target.is_file(), "the link's target was never created");
}

/// The text `save_config` returns is the file's content, so a caller never has
/// to read the disk again (and cannot pick up a concurrent writer's text).
#[test]
fn save_config_returns_the_text_it_wrote() {
    let temp = TempDir::new("returned-text");
    let path = temp.join("tessera.yml");

    let text = save_config(&path, &AppConfig::default()).expect("save");

    assert_eq!(text, fs::read_to_string(&path).expect("read back"));
}

/// The save keeps the mode of the file it replaces.
#[cfg(unix)]
#[test]
fn saving_keeps_the_mode_of_the_replaced_file() {
    let temp = TempDir::new("mode");
    let path = temp.join("tessera.yml");
    fs::write(&path, "window-max-count: 1\n").expect("write the file");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).expect("chmod 0644");

    save_config(&path, &AppConfig::default()).expect("save");

    let mode = fs::metadata(&path).expect("stat").permissions().mode() & 0o777;
    assert_eq!(mode, 0o644, "the save changed the mode to {mode:o}");
}

/// The merge takes each side's own changes, down into nested mappings, and
/// the caller's change where both sides changed the same value.
#[test]
fn a_three_way_merge_keeps_both_sides_changes() {
    use tessera_config::{WorkspaceLayoutEntry, merge_config};
    let entry = |layout| WorkspaceLayoutEntry {
        layout,
        main_pane_ratio: None,
        main_pane_count: None,
        custom: None,
    };
    let mut base = AppConfig::default();
    base.set_workspace_layout_entry(0, entry(LayoutId::Tall))
        .unwrap();
    base.set_workspace_layout_entry(1, entry(LayoutId::Tall))
        .unwrap();

    let mut ours = base.clone();
    ours.set_workspace_layout_entry(0, entry(LayoutId::Wide))
        .unwrap();
    ours.window_max_count = 2;
    let mut theirs = base.clone();
    theirs
        .set_workspace_layout_entry(1, entry(LayoutId::Column))
        .unwrap();
    theirs.window_margin_size = 17;
    theirs.window_max_count = 5;

    let merged = merge_config(Path::new("tessera.yml"), &base, &ours, &theirs).expect("merge");
    let entries = merged.workspace_layout_entries();
    assert_eq!(entries[&0].layout, LayoutId::Wide);
    assert_eq!(entries[&1].layout, LayoutId::Column);
    assert_eq!(merged.window_margin_size, 17);
    assert_eq!(
        merged.window_max_count, 2,
        "both changed it: the caller's change wins"
    );
}

#[test]
fn a_configuration_exactly_at_the_ceiling_still_loads() {
    let temp = TempDir::new("at-ceiling");
    let path = temp.join("tessera.yml");
    fs::write(&path, "#".repeat(1024 * 1024)).unwrap();

    let (config, diagnostics) = load_config(&path).unwrap();
    assert_eq!(config, AppConfig::default());
    assert!(diagnostics.is_empty());
}

/// A configuration is a few kilobytes; a file past the ceiling is refused
/// before it is decoded instead of being read whole into the daemon.
#[test]
fn an_oversized_configuration_is_refused_not_loaded() {
    let temp = TempDir::new("oversized");
    let path = temp.join("tessera.yml");
    fs::write(&path, "#".repeat(8 * 1024 * 1024)).expect("write the file");

    match load_config(&path) {
        Err(ConfigError::Read { source, .. }) => {
            assert_eq!(source.kind(), io::ErrorKind::InvalidData);
        }
        other => panic!("expected a read refusal, got {other:?}"),
    }
}
