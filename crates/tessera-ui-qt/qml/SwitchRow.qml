// SPDX-License-Identifier: GPL-3.0-or-later
// An on/off row: the switch in the control column of the form, or at the end of a card row.
// The row is the checkable control (Space and a click anywhere on it toggle it, a screen reader
// reads it as a check box); the switch shows its state.
import QtQuick
import QtQuick.Layouts
import app.tesseratiling.tessera

FieldRow {
    id: root

    // The core sizes the switch compact: its track is drawn at the dense size (`.sw`, 36×18)
    // inside the least press target, else inside the regular control height.
    property bool compact: false
    readonly property real compactHeight: Translation.values.measureMinTarget

    checkable: true
    Accessible.role: Accessible.CheckBox

    RowLayout {
        parent: root.fieldHost
        spacing: Translation.values.spacingTight

        PillSwitch {
            id: controlSwitch

            objectName: root.objectName + "-switch"
            Layout.preferredWidth: Translation.measureSwitchWidth
            Layout.preferredHeight: root.compact ? root.compactHeight : Translation.values.controlRegular
            // In a form row the press target overlaps the padding: only the track gives the height.
            Layout.topMargin: root.compact && root.formRow ? (Translation.measureSwitchHeight - root.compactHeight) / 2 : 0
            Layout.bottomMargin: Layout.topMargin
            focusPolicy: Qt.NoFocus
            checked: root.checked
            Accessible.ignored: true
            onToggled: {
                root.checked = checked;
                checked = Qt.binding(() => root.checked);
                root.toggled();
            }
        }
    }
}
