// SPDX-License-Identifier: GPL-3.0-or-later
// ShortcutsHeader.qml
// The filter of the Shortcuts page: the field that narrows the list, the title the tree gives
// it and the button that clears it. The node of the field, the page's node and the controller
// that carries what the reader did back are the ones the page hands over.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

RowLayout {
    readonly property string nodeId: page?.id ?? ""
    id: header
    // The node of the field, the page's node and the controller that carries what the reader
    // did back.
    required property var search
    required property var page
    required property var controller

    Layout.fillWidth: true
    spacing: Translation.values.spacingTight

    // The field and the example the tree gives it: one box, the example inside it, gone while
    // the reader types. The tree's name is what a reader hears (`Accessible.name`).
    FocusScope {
        readonly property string nodeId: header.search?.id ?? ""
        Layout.fillWidth: true
        implicitHeight: filter.implicitHeight

        QQC2.TextField {
            id: filter
            focus: true
            objectName: "shortcuts-filter"
            readonly property var node: header.search
            anchors.fill: parent
            enabled: node ? node.enabled : true
            implicitHeight: Translation.values.measureControlHeight
            leftPadding: Translation.values.spacingControlPadH
            rightPadding: Translation.values.spacingControlPadH
            background: Rectangle {
                objectName: "shortcuts-filter-background"
                radius: Translation.measureControlRadius
                color: Ui.surfaceBackground
                border.width: filter.activeFocus ? Translation.spacingHairline : Translation.values.measureCardBorder
                border.color: filter.activeFocus ? Translation.colorAccent : Ui.borderColor
            }
            Accessible.name: node && node.accessibleName ? node.accessibleName : Ui.text(node)
            onTextChanged: if (node && text !== (node.value || "")) header.controller.edit(node.id, text)
            Binding on text {
                value: header.search && header.search.value ? header.search.value : ""
                restoreMode: Binding.RestoreNone
            }
            // Escape goes to the page; one it does not take closes the window.
            Keys.onEscapePressed: if (!header.controller.escape()) QQC2.ApplicationWindow.window.close()
        }

        QQC2.Label {
            textFormat: Text.PlainText
            objectName: "shortcuts-filter-title"
            anchors.left: filter.left
            anchors.leftMargin: filter.leftPadding
            anchors.verticalCenter: filter.verticalCenter
            visible: header.search !== null
            opacity: filter.text === "" ? 1 : 0
            text: Ui.text(header.search)
            color: Ui.mutedText
            Accessible.ignored: true
        }
    }
    QQC2.Button {
        readonly property string nodeId: node?.id ?? ""
        objectName: "shortcuts-filter-clear"
        readonly property var node: Ui.part(header.page, "clear")
        visible: node !== null
        icon.source: Ui.symbolSource(node?.symbolArt, Ui.dark, Screen.devicePixelRatio)
        icon.color: "transparent"
        icon.width: Translation.iconSmall
        icon.height: Translation.iconSmall
        text: Ui.text(node)
        Accessible.name: text
        onClicked: header.controller.press(node.id)
    }
}
