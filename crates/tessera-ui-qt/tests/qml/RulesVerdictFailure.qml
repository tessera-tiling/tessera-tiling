// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    id: window
    width: 800
    height: 600
    visible: true
    Component.onCompleted: Ui.host = window

    // The core draws the verdict box with the accent-soft fill at every level; the level is
    // carried by the glyph and the outline.
    Rectangle {
        objectName: "rules-verdict-expected-fill"
        color: Qt.tint(Translation.colorWindowBackground, Qt.alpha(Translation.colorAccent, 0.2))
    }
    Rectangle {
        objectName: "rules-verdict-expected-level"
        color: Translation.colorDanger
    }

    RuleTester {
        node: ({
            id: "rules",
            text: "Rules",
            children: [
                { key: "label", text: "Test a window" },
                { key: "window", enabled: false, options: [], children: [] },
                { key: "verdict", levelColor: "__LEVEL_COLOR__", children: [] }
            ]
        })
        controller: ({ choose: function() {} })
        drawn: null
    }
}
