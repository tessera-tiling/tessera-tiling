// SPDX-License-Identifier: GPL-3.0-or-later
//! The colour table the running QML holds, and the pages of the window without a name that no
//! QML object defines.

use crate::support;
use crate::support::fixtures::{OpenWindow, PinnedScheme, Probe, QmlProbe};
use tessera_ui::toolkit::names::Color;

/// What Qt logs when the QML of the application reads a name nothing defines.
const UNDEFINED: [(&str, &str); 3] = [
    ("app/tesseratiling", "Unable to assign [undefined]"),
    ("app/tesseratiling", "is not defined"),
    ("app/tesseratiling", "is not a function"),
];

/// Opens each page of a window `width` wide; none reads an undefined name.
fn every_page_reads_defined_names(width: &str) {
    crate::qml_diagnostics::without_window_diagnostics(&UNDEFINED, || {
        let open = OpenWindow::builder().locale("en").open();
        assert!(open.root.set_text("preferences", "fixedWidth", width));
        support::settle();
        let sections: Vec<_> = open.state.pages().iter().map(|page| page.section).collect();
        for section in sections {
            open.show(section);
        }
    });
}

crate::support::qt_tests! {
    /// Each role of the core is a colour of the loaded `Translation`, and the roles of the
    /// theme follow the scheme.
    fn every_colour_role_resolves_and_follows_the_scheme() {
        let _light = PinnedScheme::new(false);
        let names: Vec<_> = Color::ALL.iter().map(|role| format!("color{role:?}")).collect();
        let source = format!(
            "import QtQuick\nimport app.tesseratiling.tessera\nWindow {{\n objectName: \"colors\"\n visible: true\n \
             readonly property string colors: JSON.stringify({}.map(name => String(Translation[name])))\n}}\n",
            serde_json::to_string(&names).unwrap()
        );
        let probe = QmlProbe::write_file("ColorRoles.qml", &source);
        let open = OpenWindow::builder().open_at(&probe.url);
        let read = || {
            let colors: Vec<String> = serde_json::from_str(&open.text("colors", "colors")).unwrap();
            for (name, value) in names.iter().zip(&colors) {
                assert!(value.starts_with('#'), "{name} is not a colour: {value}");
            }
            colors
        };
        let of = |role| Color::ALL.iter().position(|item| *item == role).unwrap();
        let light = read();
        for role in [Color::ToastFill, Color::ToastErrorFill, Color::ToastOsdFill] {
            let [r, g, b] = role.srgb(false);
            assert_eq!(light[of(role)], format!("#{r:02x}{g:02x}{b:02x}"), "{role:?}");
        }
        let _dark = PinnedScheme::new(true);
        let dark = read();
        for role in [Color::WindowBackground, Color::Text] {
            assert_ne!(light[of(role)], dark[of(role)], "{role:?} does not follow the scheme");
        }
    }

    fn every_wide_page_reads_defined_names() { every_page_reads_defined_names("1120"); }
    fn every_compact_page_reads_defined_names() { every_page_reads_defined_names("430"); }
}
