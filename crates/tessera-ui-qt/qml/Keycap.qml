// SPDX-License-Identifier: GPL-3.0-or-later
// A single shortcut key, with the core's keycap values.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

QQC2.Label {
    id: root

    required property var cap
    textFormat: Text.PlainText
    font.pointSize: Translation.fontPointSizeBody * root.cap.textPercent / 100
    font.weight: Translation.values.weightKeycap
    color: Ui.textColor
    leftPadding: root.cap.paddingInline
    rightPadding: root.cap.paddingInline
    topPadding: root.cap.paddingBlock
    bottomPadding: root.cap.paddingBlock
    background: Rectangle {
        radius: root.cap.radius
        color: Ui.surfaceBackground
        border.width: root.cap.borderWidth
        border.color: Ui.borderColor
        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.margins: root.cap.borderWidth
            height: root.cap.bottomBorderWidth - root.cap.borderWidth
            color: Ui.borderColor
        }
    }
}
