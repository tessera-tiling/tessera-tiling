// SPDX-License-Identifier: GPL-3.0-or-later
// A row that only says something: a note in the control column, wrapped and never elided, or
// a value after its label ("Version: 1.2"). `text` is the title, `body` the value or the note
// under it; a note without one shows its title.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

FieldRow {
    id: root

    property string body: ""

    label: body !== "" ? text : ""
    fillField: true
    background: null
    focusPolicy: Qt.NoFocus
    Accessible.role: Accessible.StaticText
    implicitHeight: Math.max(contentItem.implicitHeight + topPadding + bottomPadding, Translation.measureInfoRowMinHeight)

    QQC2.Label {
        objectName: root.objectName + "-text"
        parent: root.fieldHost
        Layout.fillWidth: true
        text: root.body !== "" ? root.body : root.text
        font.pointSize: Translation.fontPointSizeBody
        wrapMode: Text.Wrap
        elide: Text.ElideNone
        color: root.body !== "" ? Kirigami.Theme.textColor : Kirigami.Theme.disabledTextColor
        Accessible.ignored: true
    }
}
