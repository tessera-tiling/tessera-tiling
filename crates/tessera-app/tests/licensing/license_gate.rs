// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the Pro gate may be bypassed: the production call sites of the
//! functions that change the session without asking the licence port, and the
//! places that may name the licence verifier. Reads `src/` as text, minus
//! `#[cfg(test)]` items and `tests.rs` files; the classification tables live
//! with the Pro extension and `tests/cli/layout_gate.rs`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tessera_app_test_support::assert_eq;

/// `file::enclosing fn` of every production line containing `needle`,
/// definitions (`fn needle`) left out.
fn sites(needle: &str) -> BTreeSet<String> {
    // The runtime directory first: a test binary replayed from an archive on another
    // host must read the guest checkout, not the build host path.
    let manifest = std::env::var("CARGO_MANIFEST_DIR")
        .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_string());
    let root = Path::new(&manifest).join("src");
    let mut found = BTreeSet::new();
    for file in production_files(&root) {
        let text = std::fs::read_to_string(&file).expect("source file");
        let lines: Vec<&str> = text.lines().collect();
        let hidden = test_only_lines(&lines);
        let name = file
            .strip_prefix(&root)
            .expect("under src")
            .to_string_lossy()
            .replace('\\', "/");
        for (index, line) in lines.iter().enumerate() {
            if hidden[index] || !line.contains(needle) || line.trim_start().starts_with("//") {
                continue;
            }
            let defined = needle.trim_end_matches(['(', ' ', '{']);
            if line.contains(&format!("fn {defined}"))
                || line.contains(&format!("struct {defined}"))
            {
                continue;
            }
            found.insert(format!("{name}::{}", enclosing_fn(&lines[..=index])));
        }
    }
    found
}

fn production_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).expect("source dir") {
        let path = entry.expect("dir entry").path();
        let file_name = path.file_name().and_then(|name| name.to_str());
        if path.is_dir() {
            if file_name != Some("tests") {
                files.extend(production_files(&path));
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") && file_name != Some("tests.rs") {
            files.push(path);
        }
    }
    files
}

/// The name of the nearest `fn` declared at or above the last line.
fn enclosing_fn(lines: &[&str]) -> String {
    lines
        .iter()
        .rev()
        .find_map(|line| {
            let rest = &line[line.find("fn ")? + 3..];
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            (!name.is_empty()).then_some(name)
        })
        .unwrap_or_else(|| "<module>".to_owned())
}

/// Marks every line of a `#[cfg(test)]` item: its attributes and the item up
/// to its closing brace or terminating semicolon.
fn test_only_lines(lines: &[&str]) -> Vec<bool> {
    let mut hidden = vec![false; lines.len()];
    let mut index = 0;
    while index < lines.len() {
        if lines[index].trim() != "#[cfg(test)]" {
            index += 1;
            continue;
        }
        let (mut braces, mut opened) = (0i32, false);
        while index < lines.len() {
            hidden[index] = true;
            let line = lines[index].trim();
            for byte in line.bytes() {
                match byte {
                    b'{' => {
                        braces += 1;
                        opened = true;
                    }
                    b'}' => braces -= 1,
                    _ => {}
                }
            }
            index += 1;
            if (opened && braces == 0)
                || (!opened && !line.starts_with("#[") && line.ends_with(';'))
            {
                break;
            }
        }
    }
    hidden
}

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn a_custom_layout_is_activated_only_behind_the_adoption_gate() {
    // `adopt_custom_layout` asks `require(CustomLayouts)` before activating.
    assert_eq!(
        sites("activate_custom_layout("),
        set(&["wiring/custom_layouts.rs::adopt_custom_layout"])
    );
}

#[test]
fn the_reducer_is_reached_only_from_known_call_sites() {
    assert_eq!(
        sites("apply_command("),
        set(&[
            "extensions.rs::run_command",
            "wiring/config_apply.rs::apply_config",
            "wiring/config_apply.rs::apply_settings",
            "wiring/layout_arrangement.rs::follow_saved_arrangement",
            "wiring/layout_memory.rs::sync_layout_memory",
            // Asks `admit` for the command first.
            "wiring/preferences/layout.rs::stage_independent_layouts",
        ])
    );
    assert_eq!(
        sites("extensions.run_command("),
        set(&[
            "wiring/lifecycle/commands.rs::apply_classified",
            "wiring/lifecycle/commands.rs::run_command",
            // Runs only on a cloned session; custom trials still require CustomLayouts.
            "wiring/swap_acceptance.rs::refresh_stale_swap",
        ])
    );
    // The MCP dry runs apply to a scratch copy, never to the session.
    assert_eq!(
        sites(".run_command(&mut scratch"),
        set(&[
            "control/operations.rs::commit",
            "wiring/config_store/fault.rs::check_paused"
        ])
    );
    assert_eq!(
        sites("session.run_command("),
        set(&[
            "control/operations.rs::commit",
            // Looks for room on a copy; the change itself goes through `dispatch`.
            "wiring/preferences/layout.rs::dispatch_layout",
        ])
    );
}

#[test]
fn the_sync_folder_is_written_only_by_the_follower() {
    // `follow_sync` and the sync handlers ask `require(ConfigSync)` first.
    assert_eq!(sites("(self.folders)("), set(&["wiring/sync.rs::connect"]));
    assert_eq!(
        sites("folder.publish("),
        set(&["wiring/sync/export.rs::sync_export"])
    );
}

#[test]
fn sync_makes_the_path_of_a_received_name_in_one_place() {
    let in_sync = |needle: &str| -> BTreeSet<String> {
        let mut found = sites(needle);
        found.retain(|site| site.starts_with("wiring/sync"));
        found
    };
    // `file_in` refuses a name that leads out of its folder.
    assert_eq!(
        in_sync("write_atomic("),
        set(&["wiring/sync/files.rs::write_in"])
    );
    assert_eq!(
        in_sync("fs::remove_file("),
        set(&["wiring/sync/files.rs::remove_in"])
    );
    for call in ["fs::write(", "fs::rename(", "fs::remove_dir", "fs::copy("] {
        assert_eq!(in_sync(call), set(&[]), "{call}");
    }
    // The name of its own record.
    assert_eq!(
        in_sync("join(BASE_FILE)"),
        set(&["wiring/sync/records.rs::read_records"])
    );
}

#[test]
fn the_exported_files_come_only_from_the_classification() {
    // `shared_keys` keeps the Shared keys; `cap_of` admits only classified paths.
    assert_eq!(
        sites("shared_keys("),
        set(&[
            "wiring/sync/base.rs::commit",
            "wiring/sync/import.rs::sync_import",
            "wiring/sync/local.rs::restore_lost",
            "wiring/sync/local.rs::shared_settings",
        ])
    );
    // Dock comparisons and the exported document must use the same classification.
    assert_eq!(
        sites("shared_settings("),
        set(&[
            "wiring/sync.rs::keep_monitor_settings_local",
            "wiring/sync/export.rs::sync_export",
            "wiring/sync/local.rs::shared_text",
        ])
    );
    assert_eq!(
        sites("cap_of("),
        set(&[
            "wiring/sync.rs::has_place",
            "wiring/sync/import.rs::sync_candidate",
            "wiring/sync/local.rs::local_sync_files",
        ])
    );
    assert_eq!(
        sites("local_sync_files("),
        set(&[
            "wiring/sync.rs::resolve_sync_conflict",
            "wiring/sync/export.rs::sync_export",
            "wiring/sync/import.rs::sync_import",
            "wiring/sync/local.rs::restore_lost",
            "wiring/sync/local.rs::save_removed_files",
            "wiring/sync/pane.rs::sync_records",
        ])
    );
}

#[test]
fn access_is_injected_only_by_fixtures() {
    assert_eq!(sites(".with_feature_access("), BTreeSet::new());
}

#[test]
fn the_core_builds_no_licence_source() {
    // The licence source and its keys belong to the Pro extension.
    assert_eq!(sites("LicenseSource"), BTreeSet::new());
}

#[test]
fn a_profile_is_applied_only_by_the_follower_behind_its_gate() {
    assert_eq!(
        sites("apply_profile_change("),
        set(&["wiring/profiles.rs::follow_profiles"])
    );
    // The follower reads access only through `App::feature_gate`.
    let direct: BTreeSet<String> = sites("self.access")
        .into_iter()
        .filter(|site| site.starts_with("wiring/profiles.rs::"))
        .collect();
    assert_eq!(direct, BTreeSet::new());
    assert!(
        sites("self.feature_gate(Feature::CONTEXT_PROFILES)")
            .contains("wiring/profiles.rs::follow_profiles")
    );
}

#[test]
fn an_application_is_launched_only_by_a_restore_behind_the_session_gate() {
    assert_eq!(
        sites(".launch("),
        set(&["wiring/window_sessions.rs::advance_restore"])
    );
    // `restore_window_session` asks `require(WindowSessions)` before reading the file.
    assert_eq!(
        sites(".start_restore("),
        set(&["wiring/window_sessions.rs::restore_window_session"])
    );
}

#[test]
fn only_projections_and_access_transitions_consult_the_grant_snapshot() {
    let allowed = set(&[
        "wiring/license.rs::apply_feature_access",
        "wiring/preferences/model.rs::preferences_model_with",
        "wiring/tray.rs::tray_model",
    ]);
    for needle in [".granted(", ".shows("] {
        assert_eq!(sites(needle), allowed);
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    for provider in [
        "gtk-toolkit",
        "gtk",
        "adwaita",
        "macos",
        "qt",
        "windows",
        "iced",
    ] {
        for file in production_files(&root.join(format!("tessera-ui-{provider}/src"))) {
            let source = std::fs::read_to_string(&file).unwrap();
            let lines: Vec<_> = source.lines().collect();
            for (line, hidden) in lines.iter().zip(test_only_lines(&lines)) {
                assert!(
                    hidden || !line.contains(".features") && !line.contains("FeatureSet"),
                    "{}",
                    file.display()
                );
            }
        }
    }
}
