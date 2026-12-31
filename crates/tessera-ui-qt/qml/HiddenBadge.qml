// SPDX-License-Identifier: GPL-3.0-or-later
// HiddenBadge.qml
// The "+N" of the windows a picture leaves out because another one covers them. `badge` holds the
// values of the plan of `tessera-ui`, `palette` its colours in the scheme of the window and
// `unit` the pixels of one unit of the plan. The picture that holds the badge places it.
import QtQuick

Rectangle {
    id: pill

    required property var badge
    required property var palette
    property real unit: 1

    visible: !!badge && !!palette
    width: badge ? label.implicitWidth + 2 * badge.padding * unit : 0
    height: badge ? badge.height * unit : 0
    radius: badge ? badge.radius * unit : 0
    color: palette ? palette.canvas : "transparent"

    Text {
        textFormat: Text.PlainText
        id: label

        objectName: pill.objectName + "-text"
        anchors.centerIn: parent
        text: pill.badge ? pill.badge.label : ""
        font.pixelSize: pill.badge ? Math.max(1, pill.badge.textSize * pill.unit) : 1
        font.weight: pill.badge ? pill.badge.weight : Font.Normal
        color: pill.palette ? pill.palette.windowStroke : "transparent"
        Accessible.ignored: true
    }
}
