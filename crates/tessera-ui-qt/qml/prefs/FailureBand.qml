// SPDX-License-Identifier: GPL-3.0-or-later
// FailureBand.qml
// One failure of the window: the native error message, its text the lines of the core's band
// (title, then details), the line of the file it quotes and its buttons as the actions.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.InlineMessage {
    id: message

    // Which band of the window this is, in the order of the core.
    required property int place
    required property var rows
    required property bool panelOpen
    readonly property var band: JSON.parse(message.rows.bands || "[]")[message.place] ?? null
    readonly property var first: message.band?.buttons[0] ?? null
    readonly property var second: message.band?.buttons[1] ?? null
    readonly property string name: message.place === 0 ? "feedback" : "feedback-" + message.place

    objectName: message.name
    Layout.fillWidth: true
    Layout.minimumWidth: 0
    visible: !message.panelOpen && message.band !== null
    type: Kirigami.MessageType.Error
    text: message.band?.text ?? ""
    Accessible.role: Accessible.AlertMessage
    Accessible.name: message.text
    actions: [
        Kirigami.Action {
            objectName: message.name + "-retry"
            text: message.first?.label ?? ""
            enabled: message.first?.enabled ?? false
            onTriggered: message.rows.pressBand(message.place, 0)
        },
        Kirigami.Action {
            objectName: message.name + "-second"
            text: message.second?.label ?? ""
            visible: message.second !== null
            enabled: message.second?.enabled ?? false
            onTriggered: message.rows.pressBand(message.place, 1)
        }
    ]

    QQC2.Label {
        objectName: message.name + "-code"
        visible: text !== ""
        text: message.band?.code ?? ""
        textFormat: Text.PlainText
        font: Kirigami.Theme.fixedWidthFont
        wrapMode: Text.WrapAnywhere
        Accessible.name: text
    }
}
