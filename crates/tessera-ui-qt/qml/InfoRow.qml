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
    // A fact the core draws as a tag (`.tag`): the pill's measures from the core's drawn
    // values, as `peers::json::tag_json` reports them; null keeps the plain label. The pill
    // shows `body`, so the row still says what the core declared.
    property var tagPill: null

    label: body !== "" ? text : ""
    fillField: true
    background: null
    focusPolicy: Qt.NoFocus
    Accessible.role: Accessible.StaticText
    implicitHeight: Math.max(contentItem.implicitHeight + topPadding + bottomPadding, formRow ? 0 : Translation.measureInfoRowMinHeight)

    QQC2.Label {
        objectName: root.objectName + "-text"
        parent: root.fieldHost
        visible: root.tagPill === null
        Layout.fillWidth: true
        text: root.body !== "" ? root.body : root.text
        font.pointSize: Translation.fontPointSizeBody
        wrapMode: Text.Wrap
        elide: Text.ElideNone
        color: root.body !== "" ? Kirigami.Theme.textColor : Kirigami.Theme.disabledTextColor
        Accessible.ignored: true
    }

    // The tag the core declares, drawn as its pill: the brand tone of `Pill.qml`, shaped by
    // the core's measures the way the sidebar badge is, so the painted radius is the core's.
    Rectangle {
        parent: root.fieldHost
        visible: root.tagPill !== null
        Layout.alignment: Qt.AlignVCenter
        radius: root.tagPill ? root.tagPill.radius : 0
        color: "transparent"
        border.width: root.tagPill ? root.tagPill.borderWidth : 0
        border.color: Qt.alpha(Ui.accentColor, Translation.opacityDescription)
        implicitWidth: pillLabel.implicitWidth + (root.tagPill ? 2 * root.tagPill.paddingInline : 0)
        implicitHeight: pillLabel.implicitHeight + (root.tagPill ? 2 * root.tagPill.paddingBlock : 0)
        Accessible.ignored: true

        QQC2.Label {
            id: pillLabel
            anchors.centerIn: parent
            text: root.body
            font.pointSize: Translation.fontPointSizeBody * (root.tagPill ? root.tagPill.textPercent : 100) / 100
            font.weight: root.tagPill ? root.tagPill.weight : Font.Normal
            color: Ui.accentColor
            Accessible.ignored: true
        }
    }
}
