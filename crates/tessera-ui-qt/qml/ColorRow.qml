// SPDX-License-Identifier: GPL-3.0-or-later
// A colour row: the hex entry and the swatch that opens the native colour dialog.
// Typing and picking both send the value to the core for validation.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts

EntryRow {
    id: root

    // The colour the core states, as `#rrggbb`.
    property string value: ""

    signal picked(string color)

    // Whether the colour dialog is showing.
    readonly property bool dialogOpen: dialog.item ? dialog.item.visible : false

    boxMaximumWidth: Translation.measureFieldNarrowWidth
    text: value
    onEditingFinished: {
        if (text !== value) {
            picked(text);
            text = Qt.binding(() => value);
        }
    }
    onEscaped: text = Qt.binding(() => value)

    QQC2.Button {
        id: swatch

        objectName: "color-swatch"
        parent: root.fieldHost
        implicitHeight: Translation.measureSwatchHeight
        implicitWidth: Translation.values.measureSwatchWidth
        Accessible.name: root.label
        activeFocusOnTab: true
        onClicked: {
            if (dialog.item) {
                dialog.item.selectedColor = root.value === "" ? palette.highlight : root.value;
                dialog.item.open();
            }
        }

        contentItem: Rectangle {
            objectName: "color-swatch-fill"
            radius: Translation.measureCornerRadius
            // No colour stated yet: the platform has not reported its accent, which is the
            // swatch's own highlight, the same colour the dialog opens on.
            color: root.value === "" ? swatch.palette.highlight : root.value
            border.width: Translation.values.measureHairline
            border.color: swatch.palette.mid
        }
    }

    // QtQuick.Dialogs is a module of its own: a Qt without it leaves the swatch inert and the
    // window whole, instead of failing the page.
    Loader {
        id: dialog

        source: "ColorDialogHost.qml"
        active: true
        onLoaded: item.chosen.connect(hex => root.picked(hex))
    }
}
