// SPDX-License-Identifier: GPL-3.0-or-later
// A number row: a slider, then the spin box of `FieldRow` and its unit, both on the same value,
// the way draws a number (slider, field, unit; no tick marks). Either one ends an
// edit with `valueModified`: the spin box on Enter and focus loss, the slider when it is let go
// (a key press moves it one step and ends the edit at once), never on every pixel of a drag.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

FieldRow {
    id: root

    property alias value: spinbox.value
    property alias from: spinbox.from
    property alias to: spinbox.to
    // A row inside a fold draws the short field and its unit alone, no slider.
    property bool plain: false
    // The name of the slider and the field: with the unit when the row draws none.
    property string spokenName: label
    // The text box has no arrows. Only a visible slider offers steps.
    numberStep: slider.visible ? slider.stepSize : 0

    // The controls start at the column's start and stop at the width of the slider and the field,
    // so the unit stays right after them.
    fillField: true
    fieldMaximumWidth: (plain ? 0 : Translation.values.measureSliderWidth + Translation.values.spacingTight) + Translation.measureNumericWidth

    signal valueModified()
    // The text the reader typed (Enter or focus loss) and Escape: the page decides on both.
    signal textEdited(string text)
    signal escaped()
    // What the box shows: the confirmed value, or the text of the page the reader typed.
    property string typed: ""
    onTypedChanged: spinbox.contentItem.text = typed
    // The field draws the focus; the row draws no hover band.
    background: null

    // The slider and the field are the stops of the row.
    focusPolicy: Qt.NoFocus
    onActiveFocusChanged: if (activeFocus) spinbox.forceActiveFocus(focusReason)
    onClicked: spinbox.forceActiveFocus()

    // One layout for both: two items each reparented into `fieldHost` land in whatever order
    // their `parent` bindings run, and the field came out before the slider.
    RowLayout {
        parent: root.fieldHost
        Layout.fillWidth: true
        spacing: Translation.values.spacingTight

        QQC2.Slider {
            id: slider
            readonly property color mark: Ui.accentMark(Ui.surfaceBackground)

            objectName: root.objectName + "-slider"
            visible: !root.plain
            // The slider takes the width the row leaves, up to ten grid units, so the unit stays
            // inside a narrow row.
            Layout.fillWidth: true
            Layout.preferredWidth: Translation.values.measureSliderWidth
            Layout.maximumWidth: Translation.values.measureSliderWidth
            Layout.minimumWidth: Translation.measureFieldMinWidth
            // The scale bar is 16 px high.
            implicitHeight: Translation.measureSliderHandle
            leftPadding: 0
            rightPadding: 0
            opacity: slider.enabled ? 1 : Translation.opacityDisabled
            from: spinbox.from
            to: spinbox.to
            stepSize: ShellActions.numberStep()
            snapMode: ShellActions.numberSnaps() ? QQC2.Slider.SnapAlways : QQC2.Slider.NoSnap
            // The prototype's range input: a 7 px groove with the accent up to a round 16 px knob.
            background: Rectangle {
                x: slider.leftPadding
                y: slider.topPadding + slider.availableHeight / 2 - height / 2
                width: slider.availableWidth
                height: Translation.measureSliderGroove
                radius: height / 2
                color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutline)
                border.width: Translation.values.measureCardBorder
                border.color: Ui.borderColor
                Rectangle {
                    width: slider.visualPosition * parent.width
                    height: parent.height
                    radius: parent.radius
                    color: slider.mark
                }
            }
            handle: Rectangle {
                x: slider.leftPadding + slider.visualPosition * (slider.availableWidth - width)
                y: slider.topPadding + slider.availableHeight / 2 - height / 2
                width: Translation.measureSliderHandle
                height: width
                radius: width / 2
                color: slider.mark
            }
            Accessible.name: root.spokenName
            Accessible.description: root.spokenField

            // The slider follows the field (a refused or reverted value moves it back).
            Binding {
                target: slider
                property: "value"
                value: spinbox.value
                restoreMode: Binding.RestoreNone
            }

            onMoved: {
                spinbox.value = value;
                if (ShellActions.commitsSlider(pressed)) {
                    root.valueModified();
                }
            }
            onPressedChanged: {
                if (ShellActions.commitsSlider(pressed)) {
                    spinbox.value = value;
                    root.valueModified();
                }
            }
        }

        QQC2.SpinBox {
            id: spinbox

            objectName: root.objectName + "-field"
            Layout.preferredWidth: Translation.measureNumericWidth
            Accessible.name: root.spokenName
            // The unit drawn beside the box is hidden from readers: the box carries it.
            Accessible.description: root.spokenField
            editable: true
            validator: null
            valueFromText: (text, locale) => value
            // Number field is plain: no step arrows.
            up.indicator: null
            down.indicator: null
            background: Rectangle {
                implicitWidth: Translation.measureNumericWidth
                implicitHeight: Translation.values.measureControlHeight
                radius: Translation.measureControlRadius
                Kirigami.Theme.inherit: false
                Kirigami.Theme.colorSet: Kirigami.Theme.View
                color: Kirigami.Theme.backgroundColor
                border.width: Translation.values.measureCardBorder
                border.color: spinbox.activeFocus ? Ui.accentMark(color) : Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutline)
            }
            onValueModified: root.valueModified()
            Keys.onEscapePressed: {
                root.escaped();
                contentItem.text = root.typed;
            }
            Binding {
                target: spinbox.contentItem
                property: "objectName"
                value: spinbox.objectName + "-text"
            }
            Binding {
                target: spinbox.contentItem
                property: "horizontalAlignment"
                value: TextInput.AlignLeft
            }
            Connections {
                target: spinbox.contentItem
                function onEditingFinished() {
                    root.textEdited(spinbox.contentItem.text);
                }
            }
        }
    }
}
