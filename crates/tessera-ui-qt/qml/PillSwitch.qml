// SPDX-License-Identifier: GPL-3.0-or-later
// The on/off switch of every row and title: KDE `.sw`, a
// round pill track (36x18) with a 1 px outline, an accent fill when on, and a round knob with
// a 1 px ring (the on-accent colour when on, the card colour when off). One component, so no
// page draws the style's rectangular track.
import QtQuick
import QtQuick.Controls as QQC2

QQC2.Switch {
    id: root

    // The track sits at `leftPadding`: cleared, it fits the slot the layout gives it.
    leftPadding: 0
    rightPadding: 0
    implicitWidth: Translation.measureSwitchWidth
    // The track is drawn at its size; the control around it is a full press target.
    implicitHeight: Math.max(Translation.measureSwitchHeight, Translation.values.measureMinTarget)

    indicator: Rectangle {
        implicitWidth: Translation.measureSwitchWidth
        implicitHeight: Translation.measureSwitchHeight
        x: root.leftPadding
        y: parent.height / 2 - height / 2
        radius: height / 2
        color: root.checked ? Ui.accentColor : "transparent"
        border.width: Translation.values.measureHairline
        border.color: root.checked ? Ui.accentColor : Ui.mutedText

        Rectangle {
            x: root.checked ? parent.width - width - parent.border.width : parent.border.width
            anchors.verticalCenter: parent.verticalCenter
            width: parent.height - 2 * parent.border.width
            height: width
            radius: width / 2
            color: root.checked ? Translation.colorOnAccent : Ui.surfaceBackground
            border.width: Translation.values.measureHairline
            border.color: Ui.mutedText
        }
    }
}
