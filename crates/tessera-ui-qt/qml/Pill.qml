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
    // The outline and the text take this colour; an outline is dimmer than its text.
    property color tone: Ui.accentColor

    Layout.alignment: Qt.AlignVCenter
    radius: Translation.measureControlRadius
    color: "transparent"
    border.width: Translation.values.measureCardBorder
    border.color: Qt.alpha(tone, Translation.opacityDescription)
    implicitWidth: label.implicitWidth + Translation.values.spacingRelated
    implicitHeight: label.implicitHeight
    Accessible.ignored: true

    QQC2.Label {
        textFormat: Text.PlainText
        id: label

        anchors.centerIn: parent
        font.pointSize: Translation.fontPointSizeTag
        font.weight: Font.DemiBold
        color: root.tone
        Accessible.ignored: true
    }
}
