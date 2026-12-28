// SPDX-License-Identifier: GPL-3.0-or-later
// ColorRowClick.qml
// A colour row in a shown window: `dialogOpen` says whether a click on the swatch opened the dialog.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    objectName: "wrapper"
    width: 600
    height: 300
    visible: true

    readonly property string dialogOpen: String(row.dialogOpen)

    ColorRow {
        id: row
        objectName: "row"
        anchors.left: parent.left
        anchors.right: parent.right
        label: "Accent"
        value: "#336699"
        swatchValue: "#336699"
    }
}
