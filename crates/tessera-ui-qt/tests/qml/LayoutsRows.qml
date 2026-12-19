// SPDX-License-Identifier: GPL-3.0-or-later
// LayoutsRows.qml
// The Layouts page in a window, with a reader of what one cycle row shows: every visible text
// under the row, in order, as a JSON array in `row-texts.texts`.
import QtQuick
import QtQuick.Controls as QQC2
import QtTest
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    objectName: "wrapper"
    width: 1200
    height: 900
    visible: true

    LayoutGalleryPanel {
        id: panel
        anchors.fill: parent
    }

    QtObject {
        id: read
        objectName: "row-texts"
        property string texts: "[]"
    }

    TestCase {
        id: tester
        name: "LayoutsRows"
        when: false
    }

    // Reads the texts the cycle row of the layout `key` shows. False when there is no such row.
    function rowTexts(key, unused) {
        const row = tester.findChild(panel, "layout-card-" + key);
        if (!row) {
            return false;
        }
        const out = [];
        function walk(item) {
            if (!item.visible) {
                return;
            }
            if (typeof item.text === "string" && item.text.length > 0) {
                out.push(item.text);
            }
            for (let i = 0; i < item.children.length; ++i) {
                walk(item.children[i]);
            }
        }
        for (let i = 0; i < row.children.length; ++i) {
            walk(row.children[i]);
        }
        read.texts = JSON.stringify(out);
        return true;
    }
}
