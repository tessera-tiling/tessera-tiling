// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(all(target_os = "linux", tessera_qt_available))]
//! The shipped plugin carries no test driver: `tessera-ui-qt`'s `probe` feature (the QML probe of
//! the C++ shim) is on only for that crate's own tests. Inspect the library built separately
//! from the tests with the shipped features.

use std::path::{Path, PathBuf};
use std::process::Command;

const PROBE_SYMBOLS: [&str; 4] = [
    "tessera_qt_grab_png",
    "tessera_qt_cut_items",
    "tessera_qt_unnamed",
    "tessera_qt_accessible",
];

fn plugin_without_probe() -> PathBuf {
    if let Some(dir) = std::env::var_os("TESSERA_UI_PLUGIN_PREBUILT") {
        let plugin = PathBuf::from(dir).join("libtessera_ui_plugin_qt.so");
        if plugin.is_file() {
            if has_these_sources(&plugin) {
                return plugin;
            }
            eprintln!(
                "{} is refused: its build id is not {}",
                plugin.display(),
                env!("TESSERA_PLUGIN_SOURCES")
            );
        }
    }
    let target_dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .parent()
        .expect("target profile dir");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args([
            "build",
            "--locked",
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
        .filter_map(|file| file.as_str().map(PathBuf::from))
        .find(|file| file.extension().is_some_and(|extension| extension == "so"))
        .expect("cargo reported no shared library for tessera-ui-plugin-qt")
}

/// Whether the build id of `plugin` is the hash that the build script gave this test.
fn has_these_sources(plugin: &Path) -> bool {
    let output = Command::new("readelf")
        .arg("-n")
        .arg(plugin)
        .output()
        .expect("run readelf -n on the plugin");
    String::from_utf8_lossy(&output.stdout).contains(env!("TESSERA_PLUGIN_SOURCES"))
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
    assert!(
        text.lines()
            .any(|line| line.split_whitespace().last() == Some("tessera_ui_plugin")),
        "{} does not export the Qt plugin entry point",
        plugin.display()
    );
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
