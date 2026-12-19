// SPDX-License-Identifier: GPL-3.0-or-later
//! A save keeps the comments, order and spelling of the file it replaces.
//!
//! `save_config` used to serialize the whole document, so the first preference
//! change, or layout-memory save, deleted every comment of a hand-annotated
//! `tessera.yml` (190 comment lines, 13 879 -> 3 123 bytes on a reference
//! sample). It now edits the text on disk and touches only the entries whose
//! value changed.

use std::fs;
use std::path::{Path, PathBuf};

use crate::support::TempConfig;

use tessera_config::{AppConfig, ConfigError, load_config, save_config};
use tessera_core::layout::LayoutId;

/// A hand-annotated configuration: a comment above every entry, a list and a
/// preference that ships its default.
const ANNOTATED: &str = "\
# ------------------------------------------------------------------------------
# Layouts
# ------------------------------------------------------------------------------

# Layouts cycled by the layout shortcut.
# Custom layouts can be listed here too.
layouts:
  - tall
  - wide
  - maximized
  - column

# Whether tiled windows keep outer margin spacing between them.
window-margins: false

# ------------------------------------------------------------------------------
# Behavior
# ------------------------------------------------------------------------------

# Percentage step for keyboard window resize operations in 1..=100.
window-resize-step: 5.0

# Whether the mouse cursor moves to the newly focused window.
mouse-follows-focus: false
";

fn comment_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| line.trim_start().starts_with('#'))
        .collect()
}

/// Writes `text` as the configuration file and loads it.
fn load(text: &str) -> (tempfile::TempDir, PathBuf, AppConfig) {
    let temp = TempConfig::with(text);
    let (config, _) = temp.load();
    (temp.dir, temp.path, config)
}

/// The measured regression: one preference change on the annotated sample
/// changes one line and nothing else.
#[test]
fn a_preference_save_changes_one_line_of_the_annotated_sample() {
    let before = ANNOTATED.to_owned();
    assert!(comment_lines(&before).len() >= 8, "the sample is annotated");
    let (_dir, path, mut config) = load(&before);

    let mut prefs = config.preferences().unwrap();
    assert_eq!(
        prefs.window_resize_step, 5.0,
        "the sample ships the default"
    );
    prefs.window_resize_step = 12.0;
    config.set_preferences(&prefs).unwrap();
    let written = save_config(&path, &config).unwrap();

    let after = fs::read_to_string(&path).unwrap();
    assert_eq!(
        after,
        before.replacen("window-resize-step: 5.0", "window-resize-step: 12.0", 1)
    );
    assert_eq!(written, after, "the returned text is what the file holds");
    let reloaded = load_config(&path).unwrap().0;
    assert_eq!(reloaded.preferences().unwrap().window_resize_step, 12.0);

    // Nothing changed since: the next save writes the same bytes.
    save_config(&path, &config).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), after);
}

/// A key the file lacks goes after everything else; unknown keys and their
/// comments stay where they were.
#[test]
fn a_new_entry_is_appended_and_unknown_keys_stay() {
    let before = "# my notes\nfuture-key: {nested: [1, two]}  # not ours\nwindow-max-count: 8\n";
    let (_dir, path, mut config) = load(before);

    assert!(config.set_workspace_layout(1, LayoutId::Wide).unwrap());
    save_config(&path, &config).unwrap();

    let after = fs::read_to_string(&path).unwrap();
    assert!(after.starts_with(before), "{after}");
    let reloaded = load_config(&path).unwrap().0;
    assert_eq!(reloaded.workspace_layouts().get(&1), Some(&LayoutId::Wide));
    assert_eq!(reloaded.extra["future-key"], config.extra["future-key"]);
}

/// Inside a mapping only the changed entry is edited, so the comments between
/// its neighbours survive too.
#[test]
fn a_nested_edit_keeps_the_comments_around_it() {
    let before = "\
# layouts per workspace
tessera-workspace-layouts:
  # the first workspace
  \"0\": tall   # keep it
  \"1\": wide
window-max-count: 8   # windows per workspace
";
    let (_dir, path, mut config) = load(before);

    assert!(config.set_workspace_layout(1, LayoutId::Column).unwrap());
    save_config(&path, &config).unwrap();

    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        before.replace("\"1\": wide", "\"1\": column")
    );
}

/// The common layout-memory save: a workspace joins the mapping the file
/// already has, in its style, beside the comments of the others.
#[test]
fn a_new_workspace_joins_the_existing_mapping() {
    let before = "tessera-workspace-layouts:\n  \"0\": tall  # keep it\nwindow-max-count: 8\n";
    let (_dir, path, mut config) = load(before);

    assert!(config.set_workspace_layout(1, LayoutId::Wide).unwrap());
    save_config(&path, &config).unwrap();

    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "tessera-workspace-layouts:\n  \"0\": tall  # keep it\n  \"1\": wide\nwindow-max-count: 8\n"
    );
}

/// The invariant behind the rest: saving what was loaded, with nothing
/// changed, writes the same bytes, whatever the file holds.
#[test]
fn saving_an_unchanged_configuration_leaves_the_file_byte_identical() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut files = vec![("the annotated sample", ANNOTATED.to_owned())];
    for name in [
        "full-config.yml",
        "precedence.yml",
        "unknown-keys.yml",
        "user-workspace-layouts.yml",
        "comments-only.yml",
    ] {
        files.push((name, fs::read_to_string(fixtures.join(name)).unwrap()));
    }
    for (name, before) in files {
        let (_dir, path, config) = load(&before);
        save_config(&path, &config).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), before, "{name}");
    }
}

/// A list whose value changed is replaced whole; the comments around it stay.
#[test]
fn a_changed_list_keeps_every_comment_of_the_annotated_sample() {
    let before = ANNOTATED.to_owned();
    let (_dir, path, mut config) = load(&before);

    config.layouts = vec![LayoutId::Wide, LayoutId::Tall];
    save_config(&path, &config).unwrap();

    let after = fs::read_to_string(&path).unwrap();
    assert_eq!(comment_lines(&after), comment_lines(&before));
    assert_eq!(load_config(&path).unwrap().0.layouts, config.layouts);
}

/// A key dropped from the configuration leaves the file; the rest stays.
#[test]
fn a_removed_key_leaves_the_rest_of_the_file_alone() {
    let before = "# top\nlanguage: pt   # my language\nfuture-key: 1\nwindow-max-count: 8\n";
    let (_dir, path, mut config) = load(before);

    config.extra.remove("language");
    save_config(&path, &config).unwrap();

    let after = fs::read_to_string(&path).unwrap();
    assert!(!after.contains("language: pt"), "{after}");
    for kept in ["# top\n", "future-key: 1\n", "window-max-count: 8\n"] {
        assert!(after.contains(kept), "{kept:?} lost: {after}");
    }
    assert!(!load_config(&path).unwrap().0.extra.contains_key("language"));
}

/// A file with comments and no setting keeps its comments when the first
/// setting is saved, and writes only that setting.
#[test]
fn a_comment_only_file_keeps_its_comment() {
    let before = "# An empty configuration: every key falls back to the default.\n";
    let (_dir, path, mut config) = load(before);

    config.tiling_enabled = false;
    save_config(&path, &config).unwrap();

    let after = fs::read_to_string(&path).unwrap();
    assert_eq!(after, format!("{before}tiling-enabled: false\n"));
    assert!(!load_config(&path).unwrap().0.tiling_enabled);
}

/// Line endings are the file's: an edit and an appended entry both stay CRLF.
#[test]
fn a_crlf_file_stays_crlf() {
    let before = "# my notes\r\nwindow-max-count: 8\r\ntiling-enabled: true\r\n";
    let (_dir, path, mut config) = load(before);

    config.window_max_count = 6;
    config.set_workspace_layout(1, LayoutId::Wide).unwrap();
    save_config(&path, &config).unwrap();

    let after = fs::read_to_string(&path).unwrap();
    assert!(
        after.starts_with("# my notes\r\nwindow-max-count: 6\r\n"),
        "{after:?}"
    );
    assert!(!after.replace("\r\n", "").contains('\n'), "{after:?}");
    assert_eq!(load_config(&path).unwrap().0.window_max_count, 6);
}

/// Empty and null YAML documents load as defaults and must remain saveable.
#[test]
fn empty_and_null_documents_can_be_saved() {
    for before in ["---", "--- # c", "# c\n---", "---\n...\n", "~\n", "null\n"] {
        let (_dir, path, config) = load(before);
        save_config(&path, &config).unwrap();
        assert_eq!(load_config(&path).unwrap().0, config, "{before:?}");
    }
}

#[test]
fn merge_key_document_can_be_saved_after_a_preference_change() {
    let (_dir, path, mut config) = load("x-base: &b\n  window-max-count: 8\n<<: *b\n");
    config.window_max_count = 9;
    save_config(&path, &config).unwrap();
    assert_eq!(load_config(&path).unwrap().0.window_max_count, 9);
}
/// A semantic mismatch from an in-place edit must trigger the full rewrite.
#[test]
fn an_alias_side_effect_is_caught_before_saving() {
    let (_dir, path, mut config) = load("window-max-count: &n 8\nfuture-key: *n\n");
    config.window_max_count = 9;

    save_config(&path, &config).unwrap();

    assert_eq!(load_config(&path).unwrap().0, config);
}

/// A file Tessera cannot parse is not overwritten: its text may be the only
/// copy of what the user is in the middle of writing.
#[test]
fn an_unparsable_file_is_refused_and_left_as_it_is() {
    let before = "window-max-count: [unclosed\n# precious\n";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    fs::write(&path, before).unwrap();

    let error = save_config(&path, &AppConfig::default()).unwrap_err();

    assert!(matches!(error, ConfigError::Parse { .. }), "{error:?}");
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
}
