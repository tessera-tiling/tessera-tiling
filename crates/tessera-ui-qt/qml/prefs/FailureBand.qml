// SPDX-License-Identifier: GPL-3.0-or-later
// FailureBand.qml
// One failure of the window, drawn as the band of the core: its icon, its lines (title, then
// details), the line of the file it quotes and its buttons under them.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Rectangle {
    id: message

    // Which band of the window this is, in the order of the core.
    required property real inset
    required property int place
    required property var rows
    required property bool panelOpen
    readonly property var band: JSON.parse(message.rows.bands || "[]")[message.place] ?? null
    readonly property var first: message.band?.buttons[0] ?? null
    readonly property var second: message.band?.buttons[1] ?? null
    readonly property string name: message.place === 0 ? "feedback" : "feedback-" + message.place
    readonly property string text: message.band?.text ?? ""
    readonly property var metrics: message.rows.drawn ? JSON.parse(message.rows.drawn).notice : null
    readonly property color tone: Kirigami.Theme.negativeTextColor

    objectName: message.name
    Layout.fillWidth: true
    Layout.leftMargin: inset
    Layout.rightMargin: inset
    Layout.minimumWidth: 0
    implicitHeight: content.implicitHeight + 2 * (message.metrics?.block ?? 0)
    visible: !message.panelOpen && message.band !== null
    radius: message.metrics?.radius ?? 0
    color: Qt.tint(Kirigami.Theme.backgroundColor, Qt.alpha(message.tone, message.metrics?.fill ?? 0))
    border.width: message.metrics?.width ?? 0
    border.color: Qt.alpha(message.tone, message.metrics?.outline ?? 0)
    Accessible.role: Accessible.AlertMessage
    Accessible.name: message.speech
    readonly property string speech: message.band?.beforeDescription ? message.text.replace(/\n/g, " ") : message.text
    property string announced: ""

    function announceBand() {
        if (!message.band?.beforeDescription) {
            announced = "";
        } else if (visible && speech && speech !== announced) {
            announced = speech;
            Accessible.announce(speech, Accessible.Assertive);
        }
    }

    onSpeechChanged: Qt.callLater(announceBand)
    onVisibleChanged: Qt.callLater(announceBand)
    Component.onCompleted: Qt.callLater(announceBand)

    RowLayout {
        id: content

        anchors.centerIn: parent
        width: Math.max(0, parent.width - 2 * (message.metrics?.inlinePad ?? 0))
        spacing: message.metrics?.gap ?? 0

        Kirigami.Icon {
            source: "dialog-error"
            color: message.tone
            isMask: true
            Accessible.ignored: true
        }

        ColumnLayout {
            Layout.fillWidth: true

            Repeater {
                model: message.band?.lines ?? []

                QQC2.Label {
                    textFormat: Text.PlainText
                    required property var modelData
                    required property int index
                    readonly property string nodeId: modelData[0]

                    readonly property bool command: modelData[3]
                    objectName: message.name + (command ? "-code" : "-line-" + index)
                    text: modelData[1]
                    color: command || modelData[2] ? Kirigami.Theme.textColor : Ui.mutedText
                    font.family: command ? Translation.fontFixedWidth.family : Kirigami.Theme.defaultFont.family
                    font.weight: modelData[2] ? Font.DemiBold : Font.Normal
                    wrapMode: command ? Text.WrapAnywhere : Text.Wrap
                    padding: command ? Translation.values.spacingTight : 0
                    background: Rectangle {
                        objectName: parent.command ? message.name + "-code-box" : ""
                        visible: parent.command
                        color: Ui.surfaceBackground
                        radius: Translation.measureControlRadius
                    }
                    Layout.fillWidth: true
                    Accessible.ignored: true
                }
            }

            Flow {
                Layout.fillWidth: true
                spacing: message.metrics?.gap ?? 0

                QQC2.Button {
                    objectName: message.name + "-retry"
                    text: message.first?.label ?? ""
                    visible: text !== ""
                    highlighted: message.first?.prominent ?? false
                    enabled: message.first?.enabled ?? false
                    onClicked: message.rows.pressBand(message.place, 0)
                }

                QQC2.Button {
                    objectName: message.name + "-second"
                    text: message.second?.label ?? ""
                    visible: message.second !== null
                    highlighted: message.second?.prominent ?? false
                    enabled: message.second?.enabled ?? false
                    onClicked: message.rows.pressBand(message.place, 1)
                }
            }
        }
    }
}
