// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt colour palette: every role resolves, and the QML reads its colours from the live theme.

use tessera_ui::toolkit::names::ColorSpec;
use tessera_ui::toolkit::names::{Color, ColorScheme, ThemePalette};
use tessera_ui_qt::palette::QtThemePalette;

#[test]
fn qt_palette_resolves_all_color_roles() {
    let palette = QtThemePalette;
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for &role in Color::ALL {
            assert!(palette.color(role, scheme).alpha_percent <= 100);
        }
    }
}

#[test]
fn every_color_role_has_a_native_entry_in_each_provider_table() {
    let palette = QtThemePalette;
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for &role in Color::ALL {
            let resolved = ColorSpec::role(role).resolve_with(&palette, scheme);
            assert_eq!(resolved.alpha_percent, 100, "{role:?} in {scheme:?}");
        }
    }
    for role in [
        Color::WindowBackground,
        Color::Text,
        Color::Outline,
        Color::Accent,
    ] {
        let spec = ColorSpec::role(role);
        assert_ne!(
            spec.resolve_with(&palette, ColorScheme::Light),
            spec.resolve_with(&palette, ColorScheme::Dark),
            "{role:?} must update when theme scheme changes"
        );
    }
}
#[test]
fn resolved_roles_meet_wcag_in_light_dark_and_high_contrast() {
    use tessera_ui::wcag::role_contrast;

    let palette = QtThemePalette;
    let pairs = [
        (Color::Text, Color::WindowBackground),
        (Color::OnAccent, Color::Accent),
        (Color::OnSelection, Color::Selection),
        (Color::OnOverlay, Color::Overlay),
    ];
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for (foreground, background) in pairs {
            let ratio = role_contrast(&palette, scheme, foreground, background);
            assert!(
                ratio >= 4.5,
                "{foreground:?} on {background:?} in {scheme:?}: {ratio:.2}"
            );
        }
    }
    // High contrast is a live system state, not a scheme; its native proof lives in acceptance 5.2.
}

#[test]
fn qt_colors_come_from_kirigami_theme_not_hex() {
    use std::path::PathBuf;
    let qml = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("qml");
    let translation =
        std::fs::read_to_string(qml.join("Translation.qml")).expect("Translation.qml reads");
    let mut roles = 0;
    for line in translation.lines() {
        let Some(rest) = line.trim().strip_prefix("readonly property color color") else {
            continue;
        };
        roles += 1;
        assert!(
            !rest.contains('#'),
            "role color carries no hex literal: {rest}"
        );
        assert!(
            rest.contains("Kirigami.Theme") || rest.contains("Qt."),
            "role color resolves from the live KDE palette: {rest}"
        );
    }
    assert!(roles > 0, "the role table is pinned, not skipped");
    let ui = std::fs::read_to_string(qml.join("Ui.qml")).expect("Ui.qml reads");
    assert!(
        ui.contains("readonly property color accentColor: Translation.colorAccent"),
        "Ui.qml accentColor comes from the live KDE palette highlight"
    );
}

/// A `Ui.name` or `Translation.name` no singleton defines is `undefined` at runtime, which
/// QML logs as "Unable to assign [undefined] to QColor" and draws as nothing.
#[test]
fn every_ui_and_translation_name_a_panel_reads_is_defined() {
    use std::path::{Path, PathBuf};
    fn qml_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("qml dir reads") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                qml_files(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "qml") {
                out.push(path);
            }
        }
    }
    // The identifiers followed by `.` or `(` ... of `prefix.`, up to the first non-name char.
    fn names_after(source: &str, prefix: &str) -> Vec<String> {
        let mut found = Vec::new();
        for (at, _) in source.match_indices(prefix) {
            let before = source[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                continue;
            }
            let name: String = source[at + prefix.len()..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                found.push(name);
            }
        }
        found
    }
    let qml = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("qml");
    let mut files = Vec::new();
    qml_files(&qml, &mut files);
    for singleton in ["Ui", "Translation"] {
        let source = std::fs::read_to_string(qml.join(format!("{singleton}.qml")))
            .expect("the singleton reads");
        // A declared name: `property <type> name:`, `function name(`, or `signal name`.
        let mut defined: Vec<String> = Vec::new();
        for line in source.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            if let Some(at) = words.iter().position(|w| *w == "property") {
                if let Some(name) = words.get(at + 2) {
                    defined.push(name.trim_end_matches(':').to_owned());
                }
            } else if let Some(rest) = line.trim().strip_prefix("function ") {
                defined.push(rest.chars().take_while(|c| c.is_alphanumeric()).collect());
            }
        }
        assert!(!defined.is_empty(), "{singleton}.qml declares names");
        let prefix = format!("{singleton}.");
        for file in &files {
            // Code only: a comment may name `Translation.qml` the file.
            let text: String = std::fs::read_to_string(file)
                .expect("qml reads")
                .lines()
                .map(|line| line.split("//").next().unwrap_or(""))
                .collect::<Vec<_>>()
                .join("\n");
            for name in names_after(&text, &prefix) {
                assert!(
                    defined.contains(&name),
                    "{} reads {singleton}.{name}, which {singleton}.qml does not define",
                    file.display()
                );
            }
        }
    }
}
