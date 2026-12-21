// SPDX-License-Identifier: GPL-3.0-or-later
// A button as the prototype draws it on a KDE page: the card's own face with a 1 px hairline,
// not the style's filled button. `ButtonRow` draws its button the same way.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

QQC2.Button {
    id: button

    property real radius: Translation.measureControlRadius
    property color face: Ui.surfaceBackground

    implicitHeight: Translation.measureControlHeight
    leftPadding: Translation.spacingControlPadH
    rightPadding: Translation.spacingControlPadH
    font.pointSize: Translation.fontPointSizeBody

    background: Rectangle {
        implicitHeight: Translation.measureControlHeight
        radius: button.radius
        color: button.down ? Ui.controlPressedBackground : button.checked ? Ui.selectionColor : button.hovered ? Ui.controlHoverBackground : button.face
        border.width: Translation.measureCardBorder
        border.color: button.hovered || button.checked || button.visualFocus ? Ui.accentColor : Ui.borderColor
    }
}
