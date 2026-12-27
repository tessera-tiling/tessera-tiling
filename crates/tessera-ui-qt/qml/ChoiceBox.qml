// SPDX-License-Identifier: GPL-3.0-or-later
// The drop-down box of every page: the style's own ComboBox, which draws the field and its arrow.
// Overriding `background` removes the arrow (the style paints it there), so the field takes the
// View surface through the colour set instead. On a dark window the prototype ring and face come
// from the shared `PrototypeOutline` below, which hides in light and changes nothing there.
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
    // The prototype's dark field (`--field`): the face below, and the ring around the box. The
    // ring names its parent, as the rows' controls name `fieldHost`: a declared child would be
    // parented to the content item, and the ring wraps the box, not the text field inside it.
    // The property names the ring, as the copy button's does. In light the face is the theme's
    // own and the ring hides, so the style is untouched there.
    readonly property bool darkish: !!(QQC2.ApplicationWindow.window && QQC2.ApplicationWindow.window.dark)
    palette.button: darkish ? Ui.surfaceDark : Kirigami.Theme.backgroundColor
    // The custom dark face takes its paired theme text, not the selection ink.
    Binding on palette.buttonText {
        when: box.darkish
        value: Ui.textColor
    }
    PrototypeOutline {
        id: outline
        parent: box
    }
    readonly property Item ring: outline
}
