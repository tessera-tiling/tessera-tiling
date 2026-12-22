// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

ApplicationWindow {
    id: welcome
    objectName: "welcome"
    property string payload: "{}"
    property string answer: ""
    property string prompt: "[]"
    readonly property var dataModel: JSON.parse(payload)
    readonly property var words: JSON.parse(prompt)
    readonly property real inset: Kirigami.Units.largeSpacing * 2
    title: dataModel.title || ""
    width: Math.min(640, screen.width - inset * 2)
    height: Math.min(screen.height - inset * 4, body.implicitHeight + footer.height + inset * 2)
    function present() { show(); requestActivate(); main.forceActiveFocus() }
    function dismiss() { hide() }
    function ask() { consent.open(); cancel.forceActiveFocus() }
    onClosing: event => { event.accepted = false; answer = "closed" }
    Shortcut { sequence: "Escape"; enabled: !consent.visible; onActivated: welcome.answer = "closed" }
    ScrollView {
        id: scroll
        anchors.fill: parent
        contentWidth: availableWidth
        clip: true
        ColumnLayout {
            id: body
            x: welcome.inset
            y: welcome.inset
            width: scroll.availableWidth - 2 * welcome.inset
            spacing: Kirigami.Units.largeSpacing
            Kirigami.Heading { text: welcome.title; Layout.fillWidth: true; wrapMode: Text.Wrap }
            Label { text: welcome.dataModel.intro || ""; Layout.fillWidth: true; wrapMode: Text.Wrap }
            RowLayout {
                Layout.fillWidth: true
                Repeater {
                    model: welcome.dataModel.pictures || []
                    Image {
                        required property string modelData
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        Layout.preferredHeight: Kirigami.Units.gridUnit * 6
                        source: "data:image/svg+xml;charset=utf-8," + encodeURIComponent(modelData)
                        fillMode: Image.PreserveAspectFit
                        Accessible.ignored: true
                    }
                }
            }
            Label { text: welcome.dataModel.five || ""; font.bold: true }
            Repeater {
                model: (welcome.dataModel.rows || []).concat(welcome.dataModel.notes || [])
                Label { required property string modelData; text: modelData; textFormat: Text.PlainText; Layout.fillWidth: true; wrapMode: Text.Wrap }
            }
            CheckBox {
                text: welcome.dataModel.login || ""
                checked: !!welcome.dataModel.checked
                enabled: !!welcome.dataModel.available
                onClicked: welcome.answer = checked ? "on" : "off"
            }
            Label { visible: text !== ""; text: welcome.dataModel.reason || ""; Layout.fillWidth: true; wrapMode: Text.Wrap }
        }
    }
    footer: DialogButtonBox {
        Button { text: welcome.dataModel.later || ""; onClicked: welcome.answer = "later" }
        Button { id: main; text: welcome.dataModel.main || ""; highlighted: true; enabled: !!welcome.dataModel.enabled; onClicked: welcome.answer = "main" }
    }
    Dialog {
        id: consent
        anchors.centerIn: parent
        width: parent.width - 2 * welcome.inset
        modal: true
        title: welcome.words[0] || ""
        contentItem: Label { text: welcome.words[1] || ""; wrapMode: Text.Wrap; textFormat: Text.PlainText }
        onRejected: welcome.answer = "no"
        footer: DialogButtonBox {
            Button { id: cancel; text: welcome.words[2] || ""; onClicked: consent.reject() }
            Button { text: welcome.words[3] || ""; onClicked: { welcome.answer = "yes"; consent.close() } }
        }
    }
}
