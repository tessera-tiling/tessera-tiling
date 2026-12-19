// SPDX-License-Identifier: GPL-3.0-or-later
// The colour dialog of a colour row, apart from it so a Qt without QtQuick.Dialogs fails only here.
import QtQuick
import QtQuick.Dialogs

ColorDialog {
    // The colour picked, as `#rrggbb`.
    signal chosen(string color)

    onAccepted: chosen(selectedColor.toString())
}
