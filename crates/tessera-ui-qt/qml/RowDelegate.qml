// SPDX-License-Identifier: GPL-3.0-or-later
// One row of the open page: the delegate of its kind. The kinds and their delegates are the
// table of `widgets.rs`; a change of either needs the other (`tests/qml_components.rs` checks
// that they agree).
//
// The rows are a Plasma form (`FormRow.qml`): label with ":" on the left, control and help on
// the right, a heading with a rule over each group. A page whose switches carry a picture (the
// Mouse page) draws its switches and buttons as cards instead.
//
// An edit goes to `rowsModel`, which hands it to the shared row the factory built; what the
// row then shows (the value it kept, the refusal under it) comes back through the model. After
// each input a control is bound to the value of the row again, so a refused edit reverts on
// screen. The roles
// carry the prefix `row` because a delegate's own properties (`enabled`, `description`,
// `model`) would otherwise be shadowed by them.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import Qt.labs.qmlmodels
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

DelegateChooser {
    id: chooser

    // The `RowsModel` the delegates report to.
    required property var rowsModel
    property var page: null
    readonly property var nodes: {
        const items = {};
        function visit(node) {
            if (node) {
                items[node.id] = node;
                node.children.forEach(visit);
            }
        }
        visit(page);
        return items;
    }
    // How many instantiated switches of the page carry a picture.
    property int pictures: 0
    // Rows a card of the page already holds (the About log group): they take the card row, a
    // bold title with its help and the control at the end, and draw no card of their own.
    property bool inCard: false
    readonly property bool cards: ShellActions.pageCards(pictures > 0, inCard)
    // The rows are Plasma form rows even inside a group's card (the Layouts page).
    property bool formRows: false
    // The folds of the page by the group they hide, as the tree declares them (the page that
    // draws folds sets them): the heading of a group in `folds` is its fold's header, which
    // reports its press. A group the page does not fold keeps a plain heading.
    property var folds: ({})
    signal foldPressed(string id)

    // Escape on a control: sent to the page with no node. The page drops its latest draft; an
    // Escape it does not take goes on and closes the window of `item`.
    function sendEscape(item) {
        if (!rowsModel.escape())
            item.Window.window.close();
    }
    function delegateWidth(item) {
        return item.ListView.view ? item.ListView.view.width : item.implicitWidth;
    }

    role: "rowKind"

    // The heading of a group of rows; it holds no control.
    DelegateChoice {
        roleValue: "GroupHeading"

        Item {
            id: heading
            required property string rowNodeId
            readonly property var declared: chooser.nodes[rowNodeId] ?? null
            readonly property string nodeId: (Ui.part(declared, "heading") ?? declared)?.id ?? ""

            required property int index
            required property int rowPosition
            required property string rowTitle
            required property string rowGroup

            readonly property var fold: chooser.folds[rowGroup] ?? null

            width: chooser.delegateWidth(heading)
            implicitHeight: shown.item ? shown.item.implicitHeight : 0
            height: implicitHeight

            Loader {
                id: shown

                width: parent.width
                sourceComponent: heading.fold ? foldHeader : plainHeading
            }

            Component {
                id: plainHeading

                GroupHeading {
                    objectName: "row-" + heading.rowPosition
                    title: heading.rowTitle
                    Accessible.name: heading.rowTitle
                    Accessible.role: Accessible.Heading
                }
            }

            // The header of a fold: its title, the note beside it and whether its body shows
            // are the node's; a press goes back to the page.
            Component {
                id: foldHeader

                FormDelegateCollapsible {
                    objectName: "row-" + heading.rowPosition
                    art: heading.fold.symbolArt ?? null
                    label: heading.rowTitle
                    summary: heading.fold.summary ?? ""
                    selfToggle: false
                    collapsed: heading.fold.checked !== true
                    onClicked: chooser.foldPressed(heading.fold.id)
                }
            }
        }
    }

    DelegateChoice {
        roleValue: "SwitchRow"

        SwitchRow {
            id: control
            required property string rowNodeId
            readonly property var declared: chooser.nodes[rowNodeId] ?? null
            readonly property string nodeId: declared?.id ?? ""
            controlNodeId: Ui.part(declared, "control")?.id ?? ""
            descriptionNodeId: Ui.part(declared, "description")?.id ?? ""
            unitNodeId: Ui.part(declared, "unit")?.id ?? ""

            required property int index
            required property int rowPosition
            required property string rowTitle
            required property string rowDescription
            required property string rowValue
            required property bool rowActive
            required property string rowDisabledReason
            required property string rowDiagram
            required property string rowDiagramName
            required property string rowCard
            required property bool rowInFold
            readonly property bool pictured: rowDiagram !== ""
            property bool completed: false

            objectName: "row-" + rowPosition
            width: chooser.delegateWidth(control)
            label: rowTitle
            description: rowDescription
            enabled: rowActive
            QQC2.ToolTip.text: rowDisabledReason
            QQC2.ToolTip.visible: hovered && !rowActive && rowDisabledReason !== ""
            card: chooser.cards || (rowInFold && !formRow)
            formRow: chooser.formRows
            sideHelp: formRow
            compact: formRow
            leftPadding: rightPadding + (rowInFold && !formRow ? Translation.values.spacingSection : 0)
            implicitHeight: Math.max(contentItem.implicitHeight + topPadding + bottomPadding, formRow ? 0 : Translation.rowFloor(rowDescription !== ""))
            Accessible.name: rowTitle
            Accessible.description: rowActive || rowDisabledReason === "" ? rowDescription : rowDisabledReason

            Component.onCompleted: {
                if (pictured) chooser.pictures += 1;
                completed = true;
            }
            Component.onDestruction: {
                completed = false;
                if (pictured) chooser.pictures -= 1;
            }
            onPicturedChanged: if (completed) chooser.pictures += pictured ? 1 : -1

            CardSegment {
                position: control.rowCard
                visible: chooser.cards && !chooser.inCard
            }

            // The picture of a Mouse option, before its title; a switch without one gets a
            // zero-size item.
            RowDiagram {
                objectName: "row-" + control.rowPosition + "-diagram"
                parent: control.leadingHost
                shapes: control.rowDiagram
                description: control.rowDiagramName
            }

            checked: rowValue === "true"
            onToggled: {
                const wanted = checked;
                checked = Qt.binding(() => control.rowValue === "true");
                chooser.rowsModel.toggle(control.index, wanted);
            }
        }
    }

    DelegateChoice {
        roleValue: "ChoiceRow"

        ChoiceRow {
            id: control
            required property string rowNodeId
            readonly property var declared: chooser.nodes[rowNodeId] ?? null
            readonly property string nodeId: declared?.id ?? ""
            controlNodeId: Ui.part(declared, "control")?.id ?? ""
            descriptionNodeId: Ui.part(declared, "description")?.id ?? ""
            unitNodeId: Ui.part(declared, "unit")?.id ?? ""

            required property int index
            required property int rowPosition
            required property string rowTitle
            required property string rowDescription
            required property var rowOptions
            required property int rowSelected
            required property bool rowActive
            required property string rowDisabledReason
            required property bool rowInFold
            required property string rowPopupHelp

            objectName: "row-" + rowPosition
            width: chooser.delegateWidth(control)
            label: rowTitle
            description: rowDescription
            help: rowPopupHelp
            enabled: rowActive
            QQC2.ToolTip.text: rowDisabledReason
            QQC2.ToolTip.visible: hovered && !rowActive && rowDisabledReason !== ""
            card: rowInFold && !formRow
            formRow: chooser.formRows
            leftPadding: rightPadding + (rowInFold && !formRow ? Translation.values.spacingSection : 0)
            implicitHeight: Math.max(contentItem.implicitHeight + topPadding + bottomPadding, formRow ? 0 : Translation.rowFloor(rowDescription !== ""))
            textRole: "text"
            model: rowOptions.map(option => ({ text: option }))
            Accessible.name: rowTitle
            Accessible.description: rowActive || rowDisabledReason === "" ? rowDescription : rowDisabledReason

            selected: rowSelected
            onActivated: position => chooser.rowsModel.select(control.index, position)
        }
    }

    // A radio control with few options, where they stay in view: one radio button each, under
    // the title, each with the help the model hands over for it. A choice control, and a radio
    // control with more options than the profile allows, is a "ChoiceRow" pop-up instead.
    DelegateChoice {
        roleValue: "RadioRow"

        RadioRow {
            id: control

            required property string rowNodeId
            nodeId: chooser.nodes[rowNodeId]?.id ?? ""
            readonly property bool placesItself: true
            required property int index
            required property int rowPosition
            required property string rowTitle
            required property string rowDescription
            required property var rowOptions
            required property var rowOptionHelp
            required property int rowSelected
            required property bool rowActive
            required property string rowDisabledReason

            objectName: "row-" + rowPosition
            width: chooser.delegateWidth(control)
            title: rowTitle
            description: rowDescription
            spoken: rowActive || rowDisabledReason === "" ? rowDescription : rowDisabledReason
            options: rowOptions
            descriptions: rowOptionHelp
            selected: rowSelected
            enabled: rowActive
            QQC2.ToolTip.text: rowDisabledReason
            QQC2.ToolTip.visible: hovered && !rowActive && rowDisabledReason !== ""

            onChosen: position => chooser.rowsModel.select(control.index, position)
        }
    }

    DelegateChoice {
        roleValue: "EntryRow"

        EntryRow {
            id: control
            required property string rowNodeId
            readonly property var declared: chooser.nodes[rowNodeId] ?? null
            readonly property string nodeId: declared?.id ?? ""
            controlNodeId: Ui.part(declared, "control")?.id ?? ""
            descriptionNodeId: Ui.part(declared, "description")?.id ?? ""
            unitNodeId: Ui.part(declared, "unit")?.id ?? ""

            required property int index
            required property int rowPosition
            required property string rowTitle
            required property string rowDescription
            required property string rowValue
            required property string rowError
            required property string rowUnit
            required property string rowBoxWidth
            required property bool rowActive
            required property string rowDisabledReason
            required property bool rowInFold

            objectName: "row-" + rowPosition
            width: chooser.delegateWidth(control)
            label: rowTitle
            description: rowDescription
            enabled: rowActive
            QQC2.ToolTip.text: rowDisabledReason
            QQC2.ToolTip.visible: hovered && !rowActive && rowDisabledReason !== ""
            card: rowInFold && !formRow
            formRow: chooser.formRows
            leftPadding: rightPadding + (rowInFold && !formRow ? Translation.values.spacingSection : 0)
            implicitHeight: Math.max(contentItem.implicitHeight + topPadding + bottomPadding, formRow ? 0 : Translation.rowFloor(rowDescription !== ""))
            status: rowError !== "" ? Kirigami.MessageType.Error : Kirigami.MessageType.Information
            statusMessage: rowError
            Accessible.name: rowTitle
            Accessible.description: rowError !== "" ? rowError : rowActive || rowDisabledReason === "" ? rowDescription : rowDisabledReason
            unit: rowUnit
            unitObjectName: "row-" + rowPosition + "-unit"
            boxMaximumWidth: rowBoxWidth !== "" ? Ui.measure(rowBoxWidth) : Number.POSITIVE_INFINITY

            Binding {
                target: control
                property: "text"
                value: control.rowValue
                restoreMode: Binding.RestoreNone
            }

            // Enter and focus loss both end the edit; the row commits once per edit.
            onEditingFinished: chooser.rowsModel.text(control.index, control.text)
            onEscaped: {
                chooser.sendEscape(control);
                control.text = control.rowValue;
            }
        }
    }

    DelegateChoice {
        roleValue: "ColorRow"

        ColorRow {
            id: control
            required property string rowNodeId
            readonly property var declared: chooser.nodes[rowNodeId] ?? null
            readonly property string nodeId: declared?.id ?? ""
            controlNodeId: Ui.part(declared, "control")?.id ?? ""
            descriptionNodeId: Ui.part(declared, "description")?.id ?? ""
            unitNodeId: Ui.part(declared, "unit")?.id ?? ""

            required property int index
            required property int rowPosition
            required property string rowTitle
            required property string rowDescription
            required property string rowValue
            required property string rowSwatch
            required property string rowError
            required property bool rowActive
            required property string rowDisabledReason
            required property bool rowInFold

            objectName: "row-" + rowPosition
            width: chooser.delegateWidth(control)
            label: rowTitle
            description: rowDescription
            enabled: rowActive
            QQC2.ToolTip.text: rowDisabledReason
            QQC2.ToolTip.visible: hovered && !rowActive && rowDisabledReason !== ""
            card: rowInFold && !formRow
            formRow: chooser.formRows
            leftPadding: rightPadding + (rowInFold && !formRow ? Translation.values.spacingSection : 0)
            implicitHeight: Math.max(contentItem.implicitHeight + topPadding + bottomPadding, formRow ? 0 : Translation.rowFloor(rowDescription !== ""))
            Accessible.name: rowTitle
            Accessible.description: rowError !== "" ? rowError : rowActive || rowDisabledReason === "" ? rowDescription : rowDisabledReason
            status: rowError !== "" ? Kirigami.MessageType.Error : Kirigami.MessageType.Information
            statusMessage: rowError
            value: rowValue
            swatchValue: rowSwatch
            onEscaped: chooser.sendEscape(control)

            // The pick reaches the core as the text `#rrggbb`, like any edit of a text.
            onPicked: hex => chooser.rowsModel.text(control.index, hex)
        }
    }

    DelegateChoice {
        roleValue: "NumberRow"

        NumberRow {
            id: control
            required property string rowNodeId
            readonly property var declared: chooser.nodes[rowNodeId] ?? null
            readonly property string nodeId: declared?.id ?? ""
            controlNodeId: Ui.part(declared, "control")?.id ?? ""
            descriptionNodeId: Ui.part(declared, "description")?.id ?? ""
            unitNodeId: Ui.part(declared, "unit")?.id ?? ""

            required property int index
            required property int rowPosition
            required property string rowTitle
            required property string rowDescription
            required property string rowValue
            required property string rowError
            required property string rowUnit
            required property int rowFrom
            required property int rowTo
            required property bool rowActive
            required property string rowDisabledReason
            required property bool rowInFold

            objectName: "row-" + rowPosition
            width: chooser.delegateWidth(control)
            label: rowTitle
            description: rowDescription
            enabled: rowActive
            QQC2.ToolTip.text: rowDisabledReason
            QQC2.ToolTip.visible: hovered && !rowActive && rowDisabledReason !== ""
            card: rowInFold && !formRow
            formRow: chooser.formRows
            plain: !ShellActions.showNumberSlider(rowInFold)
            leftPadding: rightPadding + (rowInFold && !formRow ? Translation.values.spacingSection : 0)
            implicitHeight: Math.max(contentItem.implicitHeight + topPadding + bottomPadding, formRow ? 0 : Translation.rowFloor(rowDescription !== ""))
            from: rowFrom
            to: rowTo
            status: rowError !== "" ? Kirigami.MessageType.Error : Kirigami.MessageType.Information
            statusMessage: rowError
            Accessible.name: rowTitle
            Accessible.description: rowError !== "" ? rowError : rowActive || rowDisabledReason === "" ? rowDescription : rowDisabledReason
            unit: rowUnit
            unitObjectName: "row-" + rowPosition + "-unit"

            Binding {
                target: control
                property: "value"
                value: parseInt(control.rowValue, 10)
                // A draft the page did not take leaves the knob where it was.
                when: ShellActions.confirmedNumberText(control.rowValue)
                restoreMode: Binding.RestoreNone
            }

            typed: rowValue
            // Emitted on Enter and on focus loss, never on every key.
            onValueModified: chooser.rowsModel.text(control.index, String(control.value))
            onTextEdited: text => chooser.rowsModel.text(control.index, text)
            onEscaped: chooser.sendEscape(control)
        }
    }

    // "Test notice: [Test]": the title as the label and the action on the button. A row whose
    // action is its title has the button alone, so the words are not said twice.
    DelegateChoice {
        roleValue: "ButtonRow"

        ButtonRow {
            id: control
            required property string rowNodeId
            readonly property var declared: chooser.nodes[rowNodeId] ?? null
            readonly property string nodeId: declared?.id ?? ""
            controlNodeId: Ui.part(declared, "control")?.id ?? ""
            descriptionNodeId: Ui.part(declared, "description")?.id ?? ""
            unitNodeId: Ui.part(declared, "unit")?.id ?? ""

            required property int index
            required property int rowPosition
            required property string rowTitle
            required property string rowDescription
            required property string rowValue
            required property bool rowActive
            required property string rowDisabledReason
            required property string rowCard
            drawn: JSON.parse(chooser.rowsModel.drawn)
            required property bool rowInFold
            // The link to another page is a card of its own, a gap under the card above it.
            readonly property real gap: chooser.cards && rowCard === "only" ? Translation.values.spacingPage : 0

            objectName: "row-" + rowPosition
            width: chooser.delegateWidth(control)
            label: rowValue !== "" || card ? rowTitle : ""
            buttonText: rowValue !== "" ? rowValue : rowTitle
            text: buttonText
            description: rowDescription
            enabled: rowActive
            QQC2.ToolTip.text: rowDisabledReason
            QQC2.ToolTip.visible: hovered && !rowActive && rowDisabledReason !== ""
            card: chooser.cards || (rowInFold && !formRow)
            formRow: chooser.formRows
            leftPadding: rightPadding + (rowInFold && !formRow ? Translation.values.spacingSection : 0)
            topPadding: verticalPadding + gap
            implicitHeight: Math.max(contentItem.implicitHeight + topPadding + bottomPadding, formRow ? 0 : Translation.rowFloor(rowDescription !== ""))
            Accessible.name: rowTitle
            Accessible.description: rowActive || rowDisabledReason === "" ? rowDescription : rowDisabledReason

            CardSegment {
                position: control.rowCard
                gap: control.gap
                visible: chooser.cards && !chooser.inCard
            }

            onClicked: chooser.rowsModel.press(control.index)
        }
    }

    DelegateChoice {
        roleValue: "InfoRow"

        InfoRow {
            id: control

            required property string rowNodeId
            readonly property string nodeId: chooser.nodes[rowNodeId]?.id ?? ""
            required property int index
            required property int rowPosition
            required property string rowTitle
            required property string rowDescription
            required property string rowValue
            required property string rowTag

            objectName: "row-" + rowPosition
            width: chooser.delegateWidth(control)
            text: rowTitle
            tagPill: rowTag !== "" ? JSON.parse(rowTag) : null
            tagText: tagPill ? tagPill.text : ""
            // A tag is the control of its row, with the help under it.
            description: tagPill ? rowDescription : ""
            body: rowValue || (tagPill ? tagText : rowDescription)
            formRow: chooser.formRows
            Accessible.name: rowTitle
            Accessible.description: tagPill ? (rowValue || rowDescription) + ", " + tagText : body
        }
    }

    // A row another one draws (the small-window limit sits in the switch before it): no item,
    // no height, so the list has no gap.
    DelegateChoice {

        Item {
            width: Translation.measureOrigin
            height: Translation.measureOrigin
            visible: false
        }
    }
}
