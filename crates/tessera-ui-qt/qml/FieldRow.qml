// SPDX-License-Identifier: GPL-3.0-or-later
// The frame of a row of a page: a `FormRow` (label, controls, help, refusal) with the row's
// controls in `fieldHost` and the unit right after them. Kirigami Addons 1.7 (Debian 13) has no
// `description` or `trailing` on its text-field and spin-box delegates, and its other delegates
// draw the label beside the control, so every row composes its frame from the one delegate
// base every version has.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

FormCard.AbstractFormDelegate {
    id: root

    property string label: ""
    property string description: ""
    property var status: Kirigami.MessageType.Information
    property string statusMessage: ""
    // Written after the field, not in the label; empty draws nothing.
    property string unit: ""
    property string unitObjectName: ""
    // Whether the controls take the width the unit leaves (a text entry does, a number does not).
    property bool fillField: false
    // Card row (the Mouse page) in place of the form row.
    property bool card: false
    // The label above the controls, in bold, as a choice of radio buttons has it.
    property bool stacked: false
    // The row as the tree declares it: a horizontal flow with no padding of its own and never
    // under the least row height (`FormRow.flow`).
    property bool flow: false
    // Plasma form row (Appearance, Application, AI agents): the label aligned right
    // beside the control, the help under it or, for a switch and a button, beside it, on the page
    // with no card (`Kirigami.FormLayout`); the row pads only above and below.
    property bool formRow: false
    property bool sideHelp: false
    property bool ownCard: false
    // The card's padding a card row takes (`drawn.card`): the row spans the card.
    property real padInline: 0
    property real padBlock: 0
    // The nodes the row's help, controls and unit stand for, when the page maps them.
    property string descriptionNodeId: ""
    property string descriptionProbeNodeId: ""
    property string controlNodeId: ""
    property var numberStep: null
    property string titleNodeId: ""
    property string unitNodeId: ""
    // Where the row's controls go: each declares itself with `parent: root.fieldHost`, so the
    // bindings the delegate declares do not land in the layout.
    readonly property Item fieldHost: fields
    // The most width the controls take when they fill the column (a number stops at the width of
    // its controls, so the unit stays next to them).
    property real fieldMaximumWidth: Number.POSITIVE_INFINITY
    // The widest the box of the row grows (its named width across a stack, as the core places
    // it): the box stops there and the unit stays next to it.
    property real boxMaximumWidth: Number.POSITIVE_INFINITY
    // Where the picture of a card row goes.
    readonly property Item leadingHost: form.leadingHost

    // What the field of the row says to a reader: the focus is in the field, not on the row.
    readonly property string spokenField: [root.unit, root.Accessible.description].filter(text => text !== "").join(". ")

    focusPolicy: Qt.StrongFocus
    background: FoldBackground { control: root }

    Binding {
        target: root
        property: "horizontalPadding"
        value: root.card ? root.padInline : root.formRow ? Ui.formRowPaddingInline : root.flow ? Translation.values.spacingRelated : 0
        when: (root.flow || root.formRow) && !root.ownCard
    }
    Binding {
        target: root
        property: "verticalPadding"
        value: root.formRow ? Ui.formRowPadding : root.card ? root.padBlock : 0
        when: (root.flow || root.formRow) && !root.ownCard
    }

    // A Plasma form row has no least height (`.list.form>.row { min-height: 0 }`).
    implicitHeight: root.formRow || root.card ? contentItem.implicitHeight + topPadding + bottomPadding : Math.max(contentItem.implicitHeight + topPadding + bottomPadding, Translation.measureEntryRowMinHeight)
    font.pointSize: Translation.fontPointSizeBody

    contentItem: FormRow {
        id: form

        name: root.objectName
        label: root.label
        description: root.description
        status: root.status
        statusMessage: root.statusMessage
        card: root.card
        stacked: root.stacked
        flow: root.flow
        sideHelp: root.sideHelp
        descriptionNodeId: root.descriptionNodeId
        descriptionProbeNodeId: root.descriptionProbeNodeId
        controlNodeId: root.controlNodeId
        titleNodeId: root.titleNodeId

        RowLayout {
            id: fields

            spacing: Translation.values.spacingTight
            Layout.fillWidth: root.fillField && !form.flowing
            Layout.alignment: Qt.AlignLeft | Qt.AlignVCenter

            // The node the controls stand for, read by the peer-frame test.
            readonly property string nodeId: root.controlNodeId
            readonly property var numberStep: root.numberStep
            Layout.maximumWidth: root.fieldMaximumWidth
        }

        QQC2.Label {
            textFormat: Text.PlainText

            objectName: root.unitObjectName
            readonly property string nodeId: root.unitNodeId
            visible: root.unit !== ""
            text: root.unit
            font.pointSize: Translation.fontPointSizeBody
            color: Kirigami.Theme.disabledTextColor
            Accessible.ignored: true
        }

        // A number's controls and a box of a named width stop short of the cell: the slack goes
        // after the unit, not between.
        Item {
            visible: isFinite(root.fieldMaximumWidth) || isFinite(root.boxMaximumWidth)
            Layout.fillWidth: true
        }
    }
}
