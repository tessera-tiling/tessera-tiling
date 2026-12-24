// SPDX-License-Identifier: GPL-3.0-or-later
// A button as the prototype draws it on a KDE page: the card's own face with a 1 px hairline,
// not the style's filled button. `ButtonRow` draws its button the same way.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

LiteralButton {
    id: button

    property real radius: Translation.measureControlRadius
    property color face: Ui.surfaceBackground

    implicitHeight: Translation.values.measureControlHeight
    leftPadding: Translation.values.spacingControlPadH
    rightPadding: Translation.values.spacingControlPadH
    font.pointSize: Translation.fontPointSizeBody

    background: Rectangle {
        implicitHeight: Translation.values.measureControlHeight
        radius: button.radius
        color: button.down ? Ui.controlPressedBackground : button.checked ? Ui.selectionColor : button.hovered ? Ui.controlHoverBackground : button.face
        border.width: Translation.values.measureCardBorder
        border.color: button.hovered || button.checked || button.visualFocus ? Ui.accentColor : Ui.borderColor
    }
}
