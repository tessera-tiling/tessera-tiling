// SPDX-License-Identifier: GPL-3.0-or-later
// The keys of a shortcut, each as its key cap, joined by the sign of a combination.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

Row {
    id: root

    property var keys: []
    // The key cap values of the core; without them no cap is drawn.
    property var cap: null
    // What each cap is named after: its place follows it.
    property string namePrefix: ""
    spacing: Translation.values.spacingTight

    Repeater {
        model: root.cap ? root.keys : []
        Row {
            required property int index
            required property string modelData
            spacing: Translation.values.spacingTight
            QQC2.Label {
                textFormat: Text.PlainText
                visible: index > 0
                anchors.verticalCenter: parent.verticalCenter
                text: root.cap?.join ?? ""
                font.pointSize: Translation.fontPointSizeBody
                color: Qt.alpha(Ui.textColor, Translation.opacityDescription)
            }
            Keycap {
                objectName: root.namePrefix + index
                anchors.verticalCenter: parent.verticalCenter
                text: modelData
                cap: root.cap
            }
        }
    }
}
