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
    property string loginEdit: ""
    function focusAction() {
        if (dataModel.defaultAction === "main" && main.enabled) main.forceActiveFocus()
        else later.forceActiveFocus()
    }
    property string prompt: "[]"
    readonly property var dataModel: JSON.parse(payload)
    readonly property var words: JSON.parse(prompt)
    readonly property real inset: Kirigami.Units.largeSpacing * 2
    title: dataModel.title || ""
    width: Math.min(640, screen.width - inset * 2)
    height: Math.min(screen.height - inset * 4, body.implicitHeight + footer.height + inset * 2)
    function present() { show(); requestActivate(); focusAction() }
    function dismiss() { hide() }
    function ask() { consent.open(); cancel.forceActiveFocus() }
    onClosing: event => { event.accepted = false; if (consent.visible) consent.reject(); else answer = "closed" }
    Shortcut { sequence: "Escape"; enabled: !consent.visible; onActivated: welcome.answer = "closed" }
    Shortcut {
        sequences: ["Return", "Enter"]
        enabled: !consent.visible && welcome.answer === ""
        autoRepeat: false
        onActivated: welcome.answer = later.activeFocus ? "later" : welcome.dataModel.defaultAction
    }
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
                Label { required property string modelData; text: modelData; Accessible.name: text; textFormat: Text.PlainText; Layout.fillWidth: true; wrapMode: Text.Wrap }
            }
            LiteralCheckBox {
                text: welcome.dataModel.login || ""
                checked: !!welcome.dataModel.checked
                enabled: !!welcome.dataModel.available
                Accessible.name: text
                Accessible.description: welcome.dataModel.reason || ""
                Layout.fillWidth: true
                onClicked: welcome.loginEdit = checked ? "on" : "off"
            }
            Label { visible: text !== ""; text: welcome.dataModel.reason || ""; Layout.fillWidth: true; wrapMode: Text.Wrap }
        }
    }
    footer: GridLayout {
        columns: width <= 460 ? 1 : 2
        LiteralButton { Layout.fillWidth: true; id: later; Accessible.name: text; text: welcome.dataModel.later || ""; onClicked: welcome.answer = "later" }
        LiteralButton { Layout.fillWidth: true; id: main; Accessible.name: text; Accessible.description: welcome.dataModel.waiting || ""; text: welcome.dataModel.main || ""; highlighted: true; enabled: !!welcome.dataModel.enabled; onClicked: welcome.answer = "main" }
    }
    Dialog {
        id: consent
        anchors.centerIn: parent
        width: parent.width - 2 * welcome.inset
        modal: true
        title: welcome.words[0] || ""
        contentItem: Label { text: welcome.words[1] || ""; wrapMode: Text.Wrap; textFormat: Text.PlainText }
        onClosed: welcome.focusAction()
        onAccepted: welcome.answer = "yes"
        onRejected: welcome.answer = "no"
        footer: DialogButtonBox {
            LiteralButton { id: cancel; text: welcome.words[2] || ""; onClicked: consent.reject() }
            LiteralButton { text: welcome.words[3] || ""; onClicked: consent.accept() }
        }
    }
}
