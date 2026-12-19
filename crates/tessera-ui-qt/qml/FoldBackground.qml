// SPDX-License-Identifier: GPL-3.0-or-later
// The feedback and corners of the stock form-delegate background, reading its card only while
// it has one: the stock one reads `parent.visibleChildren` of a delegate the card has let go
// of (when the page is torn down) and logs it.
import app.tesseratiling.tessera
import QtQuick
import org.kde.kirigami as Kirigami

Kirigami.ShadowedRectangle {
    required property var control
    readonly property var siblings: control.parent ? control.parent.visibleChildren.filter(child => child.height !== 0) : []
    readonly property bool rounds: control.parent?._roundCorners === true
    readonly property real topRadius: rounds && siblings[0] === control ? Translation.measureCornerRadius : 0
    readonly property real bottomRadius: rounds && siblings[siblings.length - 1] === control ? Translation.measureCornerRadius : 0
    color: Qt.alpha(Kirigami.Theme.textColor, !control.enabled ? 0 : control.pressed ? Translation.opacityFoldPressed : control.visualFocus ? Translation.opacityFoldFocus : !Kirigami.Settings.tabletMode && control.hovered ? Translation.opacityFoldHover : 0)
    corners {
        topLeftRadius: topRadius
        topRightRadius: topRadius
        bottomLeftRadius: bottomRadius
        bottomRightRadius: bottomRadius
    }
}
