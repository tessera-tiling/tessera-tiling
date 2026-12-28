// SPDX-License-Identifier: GPL-3.0-or-later
// The drop-down box of every page: the style's own ComboBox, which draws the field and its arrow.
// Overriding `background` removes the arrow (the style paints it there), so the field takes the
// View colour set. PrototypeOutline adds a ring in dark mode without replacing the field.
import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.ComboBox {
    id: box
    // The option the session holds. Qt shows the picked option, and goes to the first one when the
    // texts change: the box returns to this one after both.
    property int selected: -1
    currentIndex: selected
    onActivated: currentIndex = Qt.binding(() => selected)
    onModelChanged: currentIndex = Qt.binding(() => selected)
    // Field height; the style's own box is shorter.
    implicitHeight: Translation.values.measureControlHeight
    Kirigami.Theme.inherit: false
    Kirigami.Theme.colorSet: Kirigami.Theme.View
    readonly property bool darkish: !!(QQC2.ApplicationWindow.window && QQC2.ApplicationWindow.window.dark)
    palette.button: darkish ? Ui.surfaceDark : Kirigami.Theme.backgroundColor
    palette.buttonText: Kirigami.Theme.textColor
    PrototypeOutline {
        id: outline
        parent: box
    }
    readonly property Item ring: outline
}
