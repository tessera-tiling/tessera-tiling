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
    // shows `body`, so the row still says what the core declared, or a `tagText` of its own at
    // the end of the row.
    property var tagPill: null
    property string tagText: body
    // The row as the tree declares it: in the compact window its tag goes under the text.
    property var declared: null
    readonly property bool tagFailure: Boolean(tagPill && tagPill.failure)
    readonly property color tagFill: tagFailure ? Translation.failureTagFill : "transparent"
    readonly property color tagInk: tagFailure ? Translation.failureTagInk : tagPill && tagPill.muted ? Ui.mutedText : Ui.tagInk

    label: body !== "" ? text : ""
    fillField: true
    background: null
    focusPolicy: Qt.NoFocus
    Accessible.role: Accessible.StaticText
    implicitHeight: Math.max(contentItem.implicitHeight + topPadding + bottomPadding, formRow ? 0 : Translation.measureInfoRowMinHeight)

    // One layout for both: two items each reparented into `fieldHost` land in whatever order
    // their `parent` bindings run.
    GridLayout {
        parent: root.fieldHost
        Layout.fillWidth: true
        columns: Ui.compact && root.declared?.stack ? 1 : 2
        columnSpacing: Translation.values.spacingRelated
        rowSpacing: Ui.space(root.declared?.lineGap)

        QQC2.Label {
            textFormat: Text.PlainText
            objectName: root.objectName + "-text"
            visible: root.tagPill === null || root.tagText !== root.body
            Layout.fillWidth: true
            text: root.body !== "" ? root.body : root.text
            font.pointSize: Translation.fontPointSizeBody
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            color: root.body !== "" ? Kirigami.Theme.textColor : Kirigami.Theme.disabledTextColor
            Accessible.ignored: true
        }

        // The tag the core declares, drawn as its pill in the ink of its tone, shaped by
        // the core's measures the way the sidebar badge is, so the painted radius is the core's.
        Rectangle {
            objectName: root.objectName + "-tag"
            readonly property string text: root.tagText
            visible: root.tagPill !== null
            Layout.alignment: Qt.AlignVCenter
            radius: root.tagPill ? root.tagPill.radius : 0
            color: root.tagFill
            border.width: root.tagFailure ? 0 : (root.tagPill ? root.tagPill.borderWidth : 0)
            border.color: root.tagFailure ? "transparent" : root.tagPill && root.tagPill.muted ? Ui.borderColor : Qt.alpha(root.tagInk, Translation.opacityDescription)
            implicitWidth: pillLabel.implicitWidth + (root.tagPill ? 2 * root.tagPill.paddingInline : 0)
            implicitHeight: pillLabel.implicitHeight + (root.tagPill ? 2 * root.tagPill.paddingBlock : 0)
            Accessible.ignored: true

            QQC2.Label {
                textFormat: Text.PlainText
                id: pillLabel
                anchors.centerIn: parent
                text: root.tagText
                font.pointSize: Translation.fontPointSizeBody * (root.tagPill ? root.tagPill.textPercent : 100) / 100
                font.weight: root.tagPill ? root.tagPill.weight : Font.Normal
                color: root.tagInk
                Accessible.ignored: true
            }
        }
    }
}
