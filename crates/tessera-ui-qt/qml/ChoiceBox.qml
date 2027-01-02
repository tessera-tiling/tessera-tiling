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
    // The name says what the box is for, and Qt gives a reader no value of a closed box: the
    // description says the chosen option, then this text. One key moves `currentIndex` to the new
    // option, back and to the new one again, and a reader hears each change: `selected` changes
    // once. `textAt` notifies nobody, so `displayText` is read to follow the texts.
    property string hint: ""
    Accessible.description: [selected < 0 || displayText === "" ? "" : textAt(selected), hint].filter(text => text !== "").join(" ")
    // Field height; the style's own box is shorter.
    implicitHeight: Translation.values.measureControlHeight
    Kirigami.Theme.inherit: false
    Kirigami.Theme.colorSet: Kirigami.Theme.View
    palette.button: Kirigami.Theme.backgroundColor
    palette.buttonText: Kirigami.Theme.textColor
    PrototypeOutline {
        id: outline
        parent: box
    }
    readonly property Item ring: outline
}
