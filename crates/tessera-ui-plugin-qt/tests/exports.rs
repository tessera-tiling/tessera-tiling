// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_os = "linux", tessera_qt_available))]
//! The shipped plugin carries no test driver: `tessera-ui-qt`'s `probe` feature (the QML probe of
//! the C++ shim) is on only for that crate's own tests, so the library this crate builds exports
//! none of its symbols.

use std::path::Path;
use std::process::Command;

const PROBE_SYMBOLS: [&str; 4] = [
    "tessera_qt_grab_png",
    "tessera_qt_cut_items",
    "tessera_qt_unnamed",
    "tessera_qt_accessible",
];

/// Builds the plugin without the probe feature and returns the shared library cargo
/// reports, wherever the target and build directories are split.
fn plugin_without_probe() -> std::path::PathBuf {
    let target_dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .parent()
        .expect("target profile dir");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args([
            "build",
            "-p",
            "tessera-ui-plugin-qt",
            "--lib",
            "--message-format=json-render-diagnostics",
            "--target-dir",
            target_dir.to_str().expect("utf8 target dir"),
        ])
        .stderr(std::process::Stdio::inherit())
        .output()
        .expect("cargo build without probe");
    assert!(output.status.success(), "cargo build without probe failed");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|message| {
            message["reason"] == "compiler-artifact"
                && message["target"]["name"] == "tessera_ui_plugin_qt"
        })
        .flat_map(|message| message["filenames"].as_array().cloned().unwrap_or_default())
        .filter_map(|file| file.as_str().map(std::path::PathBuf::from))
        .find(|file| file.extension().is_some_and(|extension| extension == "so"))
        .expect("cargo reported no shared library for tessera-ui-plugin-qt")
}

#[test]
fn shipped_plugin_exports_no_probe_symbols() {
    let plugin = plugin_without_probe();
    let output = Command::new("nm")
        .args(["-D", "--defined-only"])
        .arg(&plugin)
        .output()
        .expect("run nm -D on shipped plugin");
    assert!(
        output.status.success(),
        "nm -D {} failed: {}",
        plugin.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    let leaked: Vec<&str> = PROBE_SYMBOLS
        .into_iter()
        .filter(|symbol| text.contains(*symbol))
        .collect();
    assert!(
        leaked.is_empty(),
        "{leaked:?} exported by {} built without the probe feature:\n{}",
        plugin.display(),
        text.lines()
            .filter(|line| PROBE_SYMBOLS.iter().any(|symbol| line.contains(symbol)))
            .collect::<Vec<_>>()
            .join("\n")
    );
}
