// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt dump reports the load state that QML exposes for image sources.

use std::time::Duration;

use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui_qt::QtRuntime;
use tessera_ui_qt::platform::shim;

crate::support::qt_tests! {
    fn icon_sources_report_only_observed_load_states() {
        let Ok(_runtime) = QtRuntime::new("en", SchemeChoice::System) else {
            crate::support::skip_test("icon_probe", "Qt could not start offscreen");
            return;
        };
        let directory = tempfile::tempdir().expect("temporary image directory");
        let image = directory.path().join("loaded.ppm");
        std::fs::write(&image, b"P3\n1 1\n255\n255 0 0\n").expect("write a valid image");
        let missing = directory.path().join("missing.ppm");
        let qml = format!(
            "import QtQuick\nimport QtQuick.Window\nimport org.kde.kirigami as Kirigami\nWindow {{\n visible: true\n width: 40\n height: 40\n Column {{\n Image {{ objectName: 'loaded-image'; source: 'file://{}'; asynchronous: false; width: 1; height: 1 }}\n Image {{ objectName: 'missing-image'; source: 'file://{}'; asynchronous: false; width: 1; height: 1 }}\n Image {{ objectName: 'empty-image'; source: ''; asynchronous: false; width: 1; height: 1 }}\n Image {{ objectName: 'missing-resource'; source: 'qrc:/tessera-icon-probe/missing.png'; asynchronous: false; width: 1; height: 1 }}\n Kirigami.Icon {{ objectName: 'unmeasured-resource-icon'; source: 'qrc:/tessera-icon-probe/missing.svg'; width: 1; height: 1 }}\n Kirigami.Icon {{ objectName: 'bundled-theme-icon'; source: 'app.tesseratiling.Tessera-about-symbolic'; width: 1; height: 1 }}\n Kirigami.Icon {{ objectName: 'unknown-theme-icon'; source: 'tessera-no-such-icon-for-test'; width: 1; height: 1 }}\n Kirigami.Icon {{ objectName: 'file-icon'; source: '{}'; width: 1; height: 1 }}\n Kirigami.Icon {{ objectName: 'missing-file-icon'; source: '{}'; width: 1; height: 1 }}\n }}\n}}",
            image.display(),
            missing.display(),
            image.display(),
            missing.display(),
        );
        let file = directory.path().join("IconProbe.qml");
        std::fs::write(&file, qml).expect("write QML fixture");
        let root = shim::load_with(&format!("file://{}", file.display()), &[])
            .expect("load QML image fixture");
        assert!(crate::support::until(|| {
            root.tree_dump().is_some_and(|dump| {
                dump.lines().any(|line| {
                    line.split('\t').nth(2) == Some("loaded-image")
                        && line.split('\t').nth(14) == Some("1")
                })
            })
        }), "QML did not report the valid image as ready");
        shim::process_events(Duration::from_millis(50));
        let dump = root.tree_dump().expect("loaded window has a tree dump");
        let fields = |object_name: &str| {
            dump.lines()
                .find(|line| line.split('\t').nth(2) == Some(object_name))
                .unwrap_or_else(|| panic!("tree dump has no {object_name}"))
                .split('\t')
                .collect::<Vec<_>>()
        };
        assert_eq!(fields("loaded-image")[8], format!("file://{}", image.display()));
        assert_eq!(fields("loaded-image")[14], "1");
        assert_eq!(fields("missing-image")[14], "0");
        assert_eq!(fields("missing-resource")[8], "qrc:/tessera-icon-probe/missing.png");
        assert_eq!(fields("missing-resource")[14], "0");
        assert_eq!(fields("unmeasured-resource-icon")[8], "qrc:/tessera-icon-probe/missing.svg");
        assert_eq!(fields("unmeasured-resource-icon")[14], "");
        assert_eq!(fields("bundled-theme-icon")[14], "1");
        assert_eq!(fields("unknown-theme-icon")[14], "0");
        assert_eq!(fields("file-icon")[14], "1");
        assert_eq!(fields("missing-file-icon")[14], "0");
        assert_eq!(fields("empty-image")[8], "");
        assert_eq!(fields("empty-image")[14], "");
    }
}
