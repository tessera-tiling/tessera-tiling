// SPDX-License-Identifier: GPL-3.0-or-later
// A text-entry row: the text edit of `FieldRow`. Enter and focus loss end the edit.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

FieldRow {
    id: root

    signal editingFinished()
    signal escaped()

    fillField: true
    // The field draws the focus; the row draws no hover band.
    background: null
    Accessible.role: Accessible.EditableText
    // The field is the one stop of the row, so Shift+Tab leaves both.
    focusPolicy: Qt.NoFocus
    onActiveFocusChanged: if (activeFocus) textField.forceActiveFocus(focusReason)
    onClicked: textField.forceActiveFocus()
    implicitHeight: Math.max(contentItem.implicitHeight + topPadding + bottomPadding, Translation.measureEntryRowMinHeight)

    QQC2.TextField {
        id: textField

        objectName: root.objectName + "-field"
        parent: root.fieldHost
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        Layout.maximumWidth: root.boxMaximumWidth
        implicitHeight: Translation.values.measureControlHeight
        font.pointSize: Translation.fontPointSizeBody
        Accessible.name: root.label
        Accessible.description: root.spokenField
        text: root.text
        onTextChanged: {
            if (text !== root.text)
                root.text = text;
        }
        onEditingFinished: root.editingFinished()
        Keys.onEscapePressed: root.escaped()
    }
}
