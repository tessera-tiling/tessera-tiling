// SPDX-License-Identifier: GPL-3.0-or-later
// The keys of a shortcut, each as its key cap, joined by the sign of a combination.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

Row {
    id: root

    property var keys: []
    property var parts: {
        const sequence = []
        for (let index = 0; index < keys.length; index++) {
            if (index > 0)
                sequence.push({ text: root.cap?.join ?? "", keycap: false, decorative: false })
            sequence.push({ text: keys[index], keycap: true, decorative: false })
        }
        return sequence
    }
    // The key cap values of the core; without them no cap is drawn.
    property var cap: null
    // What each cap is named after: its place follows it.
    property string namePrefix: ""
    spacing: Translation.values.spacingTight

    Repeater {
        model: root.cap ? root.parts : []
        Loader {
            required property int index
            required property var modelData
            anchors.verticalCenter: parent.verticalCenter
            sourceComponent: modelData.keycap ? keycap : separator
            Component {
                id: separator
                QQC2.Label {
                    textFormat: Text.PlainText
                    text: modelData.text
                    font.pointSize: Translation.fontPointSizeBody
                    color: Qt.alpha(Ui.textColor, Translation.opacityDescription)
                    Accessible.ignored: modelData.decorative
                }
            }
            Component {
                id: keycap
                Keycap {
                    objectName: root.namePrefix + Math.floor(index / 2)
                    text: modelData.text
                    cap: root.cap
                    Accessible.ignored: modelData.decorative
                }
            }
        }
    }
}
