// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support::fixtures::{OpenWindow, Probe, QmlProbe};

crate::support::qt_tests! {
    /// QML asks the text controller, not the window-wide bus, for catalog text.
    fn a_text_call_is_answered_by_the_text_catalog_controller() {
        let probe = QmlProbe::write_file(
            "TextCatalogProbe.qml",
            "import QtQuick\nimport QtQuick.Controls as QQC2\nimport app.tesseratiling.tessera\n\
             QQC2.ApplicationWindow {\n width: 200\n height: 100\n visible: true\n \
             Text { objectName: \"catalog-text\"\n text: TextCatalog.tr(\"ui-nav-back\") }\n}\n",
        );
        let window = OpenWindow::builder().locale("en").open_at(&probe.url);
        let expected = window.state.text("ui-nav-back");
        assert_ne!(expected, "ui-nav-back", "the catalog words the id");
        assert_eq!(window.text("catalog-text", "text"), expected);
    }
}
