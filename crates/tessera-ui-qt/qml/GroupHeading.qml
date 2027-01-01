// SPDX-License-Identifier: GPL-3.0-or-later
// The heading of a group of rows: its title in bold at the left edge of the page and a rule
// that runs from it to the right edge, as a section of a Plasma form.
// `FormCard.FormHeader` centres its title over a card of limited width instead.
// The root is a plain item with the heading role, as `FormHeader` had it: a reader hears the
// title as a heading and can jump to it.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

Item {
    id: root

    property string title: ""

    implicitHeight: Math.max(Ui.groupTitleLine, label.implicitHeight) + Translation.spacingTitleBelow
    Accessible.role: Accessible.Heading
    Accessible.name: title

    QQC2.Label {
        textFormat: Text.PlainText
        id: label

        objectName: root.objectName + "-title"
        anchors.left: parent.left
        anchors.top: parent.top
        width: Math.min(implicitWidth, Math.max(0, root.width - Translation.values.spacingRelated))
        text: root.title
        // `h3` 19.56 px line box.
        lineHeightMode: Text.FixedHeight
        lineHeight: Ui.groupTitleLine
        font.pointSize: Translation.fontPointSizeBody
        font.weight: Translation.values.weightGroupHeading
        color: Ui.groupHeadingColor
        elide: Text.ElideRight
        Accessible.role: Accessible.Heading
        Accessible.name: root.title
    }

    Rectangle {
        objectName: root.objectName + "-rule"
        // The rule starts after the words of the title and is the page's hairline colour, as the
        // cards' outlines are.
        x: label.x + label.contentWidth + Translation.values.spacingRelated
        width: Math.max(0, root.width - x)
        height: Translation.values.measureHairline
        anchors.verticalCenter: label.verticalCenter
        color: Ui.borderColor
    }
}
