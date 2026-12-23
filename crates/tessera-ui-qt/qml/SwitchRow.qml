// SPDX-License-Identifier: GPL-3.0-or-later
// An on/off row: the switch in the control column of the form, or at the end of a card row.
// The row is the checkable control (Space and a click anywhere on it toggle it, a screen reader
// reads it as a check box); the switch shows its state.
//
// A switch may carry a limit (`limit`, the rules page's "Float small windows"): the number, its
// unit and the switch, in that order in one line, the number off while the switch is.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

FieldRow {
    id: root

    // The limit beside the switch: its `title`, `unit`, `active` and the `from`/`to` of its
    // number; `null` for a switch with none.
    property var limit: null
    property alias limitValue: limitField.value

    // The core sizes the switch compact: its track is drawn at the dense size (`.sw`, 36×18)
    // inside the least press target, else inside the regular control height.
    property bool compact: false
    readonly property real compactHeight: Translation.values.measureMinTarget

    // The number was edited (Enter or focus loss), not on every key.
    signal limitModified()

    checkable: true
    Accessible.role: Accessible.CheckBox

    RowLayout {
        parent: root.fieldHost
        spacing: Translation.values.spacingTight

        QQC2.SpinBox {
            id: limitField

            objectName: root.objectName + "-limit"
            visible: root.limit !== null
            editable: true
            enabled: root.limit !== null && root.limit.active
            from: root.limit ? root.limit.from : 0
            to: root.limit ? root.limit.to : 0
            Accessible.name: root.limit ? root.limit.title : ""
            onValueModified: root.limitModified()
        }

        QQC2.Label {
            textFormat: Text.PlainText
            objectName: root.objectName + "-limit-unit"
            visible: root.limit !== null
            text: root.limit ? root.limit.unit : ""
            color: Kirigami.Theme.disabledTextColor
            Accessible.ignored: true
        }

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
