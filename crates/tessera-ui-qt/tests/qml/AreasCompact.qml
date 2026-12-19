// SPDX-License-Identifier: GPL-3.0-or-later
// AreasCompact.qml
// The areas page at the core's narrowest width, where it stacks its lines.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    objectName: "wrapper"
    width: @NARROW_WIDTH@
    height: 900
    visible: true

    property bool compact: true

    // `Root::invoke_text("scrollTo", "", y)`: the test scrolls the page to `y`.
    function scrollTo(unused, y) {
        panel.contentItem.contentY = y;
    }

    AreasPanel {
        id: panel
        anchors.fill: parent
    }
}
