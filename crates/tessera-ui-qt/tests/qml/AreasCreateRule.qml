// SPDX-License-Identifier: GPL-3.0-or-later
// AreasCreateRule.qml
// The areas page in a window of its own, 600 px wide.
import QtQuick
import app.tesseratiling.tessera

Window {
    objectName: "wrapper"
    width: 600
    height: 800
    visible: true

    AreasPanel {
        anchors.fill: parent
    }
}
