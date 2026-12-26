// SPDX-License-Identifier: GPL-3.0-or-later
// A drop-down row: the box in the control column, as wide as its longest option and never
// wider than the column; the compact window gives it the whole column. When the options
// explain themselves, the help of the one the box shows is a label under it
// (`help`, from the neutral rows of `tessera_ui`).
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

FieldRow {
    id: root

    // The compact window has no room for a box that stops short: it takes the whole column.
    readonly property bool compact: Ui.compact

    property alias model: box.model
    property alias textRole: box.textRole
    property alias selected: box.selected
    property alias currentIndex: box.currentIndex
    // The help of the option the box shows; empty draws no label.
    property string help: ""

    signal activated(int index)

    fillField: true
    Accessible.role: Accessible.ComboBox
    // The box is the one stop of the row: it has the keys that open the list and move in it.
    focusPolicy: Qt.NoFocus
    onActiveFocusChanged: if (activeFocus) box.forceActiveFocus(focusReason)
    onClicked: {
        box.forceActiveFocus();
        box.popup.open();
    }

    Component.onCompleted: Ui.host = QQC2.ApplicationWindow.window ?? Ui.host

    ColumnLayout {
        parent: root.fieldHost
        Layout.fillWidth: true
        spacing: Translation.values.spacingTight

        ChoiceBox {
            id: box

            objectName: root.objectName + "-box"
            Layout.fillWidth: true
            Layout.maximumWidth: root.compact ? Number.POSITIVE_INFINITY : implicitWidth
            Layout.preferredHeight: Translation.values.measureControlHeight
            Layout.alignment: root.compact || root.formRow ? Qt.AlignLeft : Qt.AlignRight
            implicitContentWidthPolicy: QQC2.ComboBox.WidestText
            Accessible.name: root.label
            Accessible.description: [root.spokenField, root.help].filter(text => text !== "").join(" ")
            onActivated: position => root.activated(position)
        }

        QQC2.Label {
            textFormat: Text.PlainText
            objectName: root.objectName + "-help"
            visible: root.help !== ""
            Layout.fillWidth: true
            text: root.help
            font: Kirigami.Theme.smallFont
            wrapMode: Text.Wrap
            color: Ui.mutedText
            Accessible.ignored: true
        }
    }
}
