// SPDX-License-Identifier: GPL-3.0-or-later
// A small outlined label: the "You are here" mark of a card and the state of a window. It takes
// no input; the filter chips are native buttons.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Rectangle {
    id: root

    property alias text: label.text
    property var values: null
    // The size the text share of `values` counts from: that of the text the pill stands beside.
    property real basePoints: Translation.fontPointSizeBody
    property real maximumRadius: values?.radius ?? Translation.measureControlRadius
    property color ink: tone
    property color fill: "transparent"
    readonly property real inlinePadding: values ? values.paddingInline : Translation.values.spacingRelated / 2
    // The weight of the words where `values` gives none.
    property int weight: Translation.values.weightTag
    // The outline and the text take this colour; an outline is dimmer than its text.
    property color tone: Ui.accentColor

    Layout.alignment: Qt.AlignVCenter
    radius: Math.min(maximumRadius, height / 2, width / 2)
    color: root.fill
    border.width: root.fill.a > 0 ? 0 : (values ? values.borderWidth : Translation.values.measureCardBorder)
    border.color: root.fill.a > 0 ? "transparent" : Qt.alpha(tone, Translation.opacityDescription)
    implicitWidth: label.implicitWidth + 2 * inlinePadding
    implicitHeight: label.implicitHeight + (values ? 2 * values.paddingBlock : 0)
    Accessible.ignored: true

    QQC2.Label {
        textFormat: Text.PlainText
        id: label

        anchors.centerIn: parent
        width: Math.max(0, root.width - 2 * root.inlinePadding)
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        font.pointSize: root.values ? root.basePoints * root.values.textPercent / 100 : Translation.fontPointSizeTag
        font.weight: root.values ? root.values.weight : root.weight
        color: root.ink
        Accessible.ignored: true
    }
}
