// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

QQC2.Button {
    id: button

    property real primaryFill: 0

    Binding on background {
        when: button.enabled && button.primaryFill > 0
        value: Rectangle {
            visible: button.enabled && button.primaryFill > 0
            radius: Translation.measureControlRadius
            implicitHeight: Translation.values.measureControlHeight
            color: Qt.tint(button.down ? Ui.controlPressedBackground : Ui.surfaceBackground, Qt.alpha(Ui.accentColor, button.primaryFill))
            border.width: Translation.measureControlBorder
            border.color: Ui.accentColor
        }
    }
}
