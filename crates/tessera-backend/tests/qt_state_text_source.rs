// SPDX-License-Identifier: GPL-3.0-or-later
//! Direct QML state-colour bindings must distinguish icons from readable text.
use std::{
    fs,
    path::{Path, PathBuf},
};

fn scan(dir: &Path, faults: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("QML directory") {
        let entry = entry.expect("QML directory entry");
        let path = entry.path();
        if path.is_dir() {
            scan(&path, faults);
        } else if path.extension().is_some_and(|ext| ext == "qml") {
            let source = fs::read_to_string(&path).expect("QML source");
            for (line, text) in source.lines().enumerate() {
                let text = text.trim();
                let state = ["negativeTextColor", "neutralTextColor", "positiveTextColor"]
                    .iter()
                    .any(|name| text.contains(name));
                let color_binding =
                    text.starts_with("color:") || text.contains("palette.buttonText =");
                if state
                    && color_binding
                    && !text.contains("Translation.stateText(")
                    && !text.contains("// state-color: non-text")
                {
                    faults.push(format!("{}:{}: {text}", path.display(), line + 1));
                }
            }
        }
    }
}

#[test]
fn qml_state_text_does_not_use_raw_theme_colors() {
    let manifest = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR")
            .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_owned()),
    );
    let root = manifest.parent().expect("workspace crates directory");
    let mut faults = Vec::new();
    scan(&root.join("tessera-ui-qt/qml"), &mut faults);
    assert!(
        faults.is_empty(),
        "raw state text bindings:\n{}",
        faults.join("\n")
    );
}
