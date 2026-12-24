// SPDX-License-Identifier: GPL-3.0-or-later
// SettingsCell.qml
// One item of the settings page: the form row of the control a row holds, or the heading, the
// note, the line of text, the box or the picture the tree declares. The item the page declares, the values it
// drew the page with and the controller that carries what the reader did back are the ones the
// page hands over.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard
import app.tesseratiling.tessera

Item {
    id: cell
    required property string modelData
    readonly property string key: modelData
    required property int index
    // What the page hands over: the items it declares, the values it drew the page with and the
    // controller that carries what the reader did back.
    required property var specs
    required property var drawn
    required property var model
    required property bool pageCards
    required property bool dark
    required property var controller

    readonly property var spec: cell.specs[key] ?? ({ type: "", node: null, group: null, position: 0, count: 1 })
    // A card row in place of a Plasma form row: on a page of cards, or in a list drawn as a card.
    readonly property bool cards: pageCards || spec.listed === true
    // Whether the row paints its part of the card; the block of a page of cards paints its own.
    readonly property bool ownCard: spec.listed === true || (pageCards && owner === "")
    readonly property var node: spec.node
    readonly property var group: spec.group
    readonly property string kind: spec.type
    readonly property string anchor: node ? (node.key ?? "") : ""
    readonly property string owner: spec.owner ?? ""
    // An item that draws its node with everything in it. The core takes its height, so what follows stands below it.
    readonly property bool whole: ["note", "status", "line", "box", "integration"].includes(kind) || (node?.kind === "Info" && (kind === "text" || kind === "heading"))
    readonly property string nodeId: (kind === "row" || whole) && node ? node.id : ""
    // The title of a group whose other parts are items of their own.
    readonly property string titleOf: kind === "text" && !whole && node ? node.id : ""
    readonly property bool placesItself: whole || slotLoader.item?.flow === false
    readonly property string descriptionProbeId: kind === "row" && description !== null ? description.id : ""
    readonly property bool described: kind === "row" && description !== null
    // The undo row declares its title and count in a `copy` group, and the button beside them.
    readonly property var heading: Ui.part(Ui.part(node, "copy"), "title")
    // A switch or a field a bare group holds is a row of its own, its control the node itself.
    readonly property var control: Ui.part(node, "control") ?? Ui.part(node, "tool") ?? (node && (node.kind === "Switch" || node.kind === "TextField") ? node : null) ?? (heading ? ((node.children ?? []).find(child => child.kind === "Button") ?? null) : null)
    readonly property var description: Ui.part(node, "description") ?? (heading ? Ui.part(Ui.part(node, "copy"), "description") : null)
    // What a reader hears after the title of the row: the core's words, also why it is off.
    readonly property string spoken: Ui.spoken(choice ?? control) || Ui.text(description)
    // The strip that picks the format of the command: one toggle each.
    readonly property var formats: Ui.part(node, "format") ? Ui.part(node, "format").children.filter(child => child.kind === "Chip") : []
    readonly property var unit: Ui.part(node, "unit")
    readonly property var refusal: Ui.part(node, "error")
    readonly property var diagram: Ui.part(node, "diagram")
    readonly property var line: Ui.part(node, "line")
    readonly property var command: Ui.part(line, "command") ?? Ui.part(node, "command")
    readonly property var copy: Ui.part(line, "copy") ?? Ui.part(group, "copy") ?? Ui.part(node, "copy")
    // The pop-up of a choice: the control itself, or the one a help line sits beside.
    readonly property var choice: control && control.kind === "Choice" ? control : Ui.part(control, "popup")
    // The drag modifier of Mouse: its label and key caps, and the link to the page that edits them.
    readonly property var keys: Ui.part(node, "keys")
    readonly property var keyLink: Ui.part(node, "shortcuts")
    readonly property var options: control && control.kind === "Group" && !choice ? control.children.filter(child => Ui.part(child, "radio") !== null) : []
    // The lines and the buttons of the integration group, the boxes of a group of tools.
    readonly property var lines: node ? node.children.filter(child => child.kind !== "Button" && child.name !== "title") : []
    readonly property var actions: Ui.parts(node, "action")
    readonly property var tools: Ui.parts(node, "tool")
    readonly property var toolDescriptions: Ui.parts(node, "tool-description")
    readonly property var footerGroup: node ? (node.children.find(child => child.kind === "Group" && child.name !== "control") ?? null) : null
    readonly property bool failed: refusal !== null
    // The gate of a Pro feature: its lines and the button that opens the Pro page.
    readonly property var gateLines: Ui.parts(Ui.part(node, "text"), "line")
    readonly property var gateAction: Ui.part(node, "action")
    // A row a page builds itself: the column of its copy, then its controls at the end.
    readonly property var formCopy: Ui.part(node, "copy") && Ui.part(node, "copy").kind === "Group" ? Ui.part(node, "copy") : null
    readonly property bool formed: formCopy !== null && Ui.part(formCopy, "snapshots") === null && Ui.part(node, "control") === null
    readonly property var formLines: formCopy ? formCopy.children : []
    // What stands before the copy (a decorative glyph) and the controls after it, in tree order.
    readonly property var formLead: formed ? node.children.slice(0, node.children.indexOf(formCopy)) : []
    readonly property var formControls: formed ? node.children.slice(node.children.indexOf(formCopy) + 1) : []
    readonly property string slot: spec.count === 1 ? "only" : (spec.position === 0 ? "first" : (spec.position === spec.count - 1 ? "last" : "middle"))

    Component {
        id: levelsPart
        ColumnLayout {
            readonly property bool flow: false
            QQC2.Button {
                flat: true
                text: Ui.text(cell.heading)
                onClicked: cell.controller.press(cell.heading.id)
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: Ui.text(cell.description)
            }
            Flow {
                Layout.fillWidth: true
                Repeater {
                    model: Ui.part(cell.node, "level").children
                    QQC2.Button {
                        required property var modelData
                        // `Ui.redraw` gives the focus back by this name.
                        objectName: modelData.id
                        text: Ui.text(modelData)
                        checked: modelData.checked === true
                        checkable: true
                        highlighted: checked
                        contentItem: QQC2.Label {
                            text: parent.text
                            textFormat: Text.PlainText
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                            color: parent.checked ? Translation.colorOnAccent : Ui.textColor
                        }
                        Accessible.name: Ui.text(cell.heading) + " " + text
                        // Qt clears the mark on a press; the page decides which level is chosen.
                        onClicked: {
                            checked = Qt.binding(() => modelData.checked === true);
                            cell.controller.press(modelData.id);
                        }
                        background: Rectangle {
                            radius: Translation.measureControlRadius
                            color: parent.checked ? Ui.accentColor : Ui.surfaceBackground
                        }
                    }
                }
            }
        }
    }

    // The component that draws the item.
    readonly property Component chosen: {
        switch (kind) {
        case "spacing": return spacingPart;
        case "integration": return integrationPart;
        case "heading": return Ui.text(node) !== "" ? headingPart : null;
        case "status": return statusPart;
        case "note": return notePart;
        case "text": return textPart;
        case "line": return linePart;
        case "actions": return actionsPart;
        case "button": return plainButtonPart;
        case "box": return boxPart;
        case "tree": return treePart;
        case "fold": return foldPart;
        case "row":
            if (Ui.part(node,"level")) return levelsPart;
            if (command)
                return commandPart;
            if (formed)
                return formPart;
            if (!control)
                return keys ? modifierPart : null;
            if (choice)
                return choicePart;
            if (control.kind === "Group")
                return radioPart;
            if (control.kind === "Switch")
                return switchPart;
            if (control.kind === "Number")
                return numberPart;
            if (control.kind === "Entry" || control.kind === "TextField")
                return control.enabled ? entryPart : commandPart;
            if (control.kind === "Color")
                return colorPart;
            if (control.kind === "Button" || control.kind === "Link")
                return buttonPart;
            return null;
        }
        return null;
    }

    objectName: kind === "row" || kind === "status" ? "settings-item-" + anchor : (kind === "spacing" ? "settings-item-spacing" : "")
    Layout.fillWidth: true
    implicitHeight: kind === "heading" ? (chosen ? Math.ceil(Ui.groupTitleLine + (whole ? 0 : Translation.spacingTitleBelow)) : 0) : (slotLoader.item ? slotLoader.item.implicitHeight : 0)
    visible: chosen !== null

    // Escape on a control: sent to the page with no node. The page drops its latest draft; an
    // Escape it does not take goes on and closes the window of `item`.
    function sendEscape(item) {
        if (!controller.escape())
            item.Window.window.close();
    }

    Loader {
        id: slotLoader
        width: cell.width
        sourceComponent: cell.chosen
    }

    // A block of the page with no form row, drawn node by node.
    Component {
        id: treePart

        TreeNodeView {
            node: cell.node
            controller: cell.controller
        }
    }

    Component {
        id: spacingPart

        SpacingPreview {
            id: preview
            node: cell.node
            drawn: cell.drawn
            dark: cell.dark
        }
    }

    // The opt-in integration (the GNOME Shell extension): its lines, then a button for each
    // change it offers. A button only opens the consent question.
    Component {
        id: integrationPart

        FormCard.FormCard {
            objectName: "integration-panel"

            FormCard.FormHeader {
                title: Ui.text(Ui.part(cell.node, "title"))
            }

            // The model is a count: the delegates stay while the group keeps its lines.
            Repeater {
                model: cell.lines.length

                FormCard.FormTextDelegate {
                    required property int index
                    readonly property var line: cell.lines[index] ?? null
                    objectName: "integration-" + (line ? line.name : "")
                    text: Ui.text(line)
                    textItem.wrapMode: Text.Wrap
                    textItem.elide: Text.ElideNone
                    Accessible.name: text
                }
            }

            Repeater {
                model: cell.actions.length

                FormCard.FormButtonDelegate {
                    required property int index
                    readonly property var entry: cell.actions[index] ?? null
                    objectName: "integration-" + (entry ? entry.key : "")
                    enabled: entry ? entry.enabled : false
                    text: Ui.text(entry)
                    Accessible.name: text
                    onClicked: cell.controller.press(entry.id)
                }
            }

            FormCard.FormTextDelegate {
                objectName: "integration-result"
                visible: cell.model.result !== null
                text: cell.model.result ? cell.model.result.text : ""
                textItem.wrapMode: Text.Wrap
                textItem.elide: Text.ElideNone
                Accessible.name: text
            }
        }
    }

    Component {
        id: headingPart

        GroupHeading {
            objectName: "settings-group-" + (cell.node ? (cell.node.key ?? "") : "")
            title: Ui.text(cell.node)
            Accessible.name: title
            Accessible.role: Accessible.Heading
        }
    }

    // What the listener does now: the status in bold, the line that says more under it, and
    // a bar that is green while the switch is on. The line is the model's, not a node's.
    Component {
        id: statusPart

        StatusBand {
            objectName: "settings-note-" + cell.anchor
            readonly property bool gate: cell.gateLines.length > 0
            text: gate ? Ui.text(cell.gateLines[0]) : (cell.model.mcp ? cell.model.mcp.title : Ui.text(cell.node))
            detail: gate ? Ui.text(cell.gateLines[1] ?? null) : (cell.model.mcp ? cell.model.mcp.detail : "")
            statusOn: !gate && cell.model.mcp ? cell.model.mcp.on : false
            symbol: gate ? (cell.node.symbol ?? "") : (cell.model.mcp ? cell.model.mcp.symbol : "")
            actionText: Ui.text(cell.gateAction)
            onActionClicked: cell.controller.press(cell.gateAction.id)
        }
    }

    Component {
        id: notePart

        QQC2.Label {
            textFormat: Text.PlainText
            objectName: "settings-note-" + cell.anchor
            width: cell.width
            wrapMode: Text.Wrap
            text: Ui.text(cell.node)
            font: Kirigami.Theme.smallFont
            color: Kirigami.Theme.disabledTextColor
            Accessible.name: text
        }
    }

    // A line of text a bare group holds: a name, a path, a value.
    Component {
        id: textPart

        QQC2.Label {
            textFormat: Text.PlainText
            objectName: "settings-text-" + cell.anchor
            width: cell.width
            wrapMode: Text.Wrap
            text: Ui.text(cell.node)
            Accessible.name: text
        }
    }

    // A name with its notes under it and its buttons beside it: a saved session, a profile.
    Component {
        id: linePart

        FieldRow {
            id: lineRow
            objectName: "settings-line-" + cell.anchor
            width: cell.width
            // The card is as high as the room of the row.
            height: Math.max(implicitHeight, cell.height)
            label: Ui.text(cell.spec.title)
            description: (cell.spec.notes ?? []).map(note => Ui.text(note)).join("\n")
            card: cell.cards
            flow: cell.cards
            padInline: cell.drawn && cell.drawn.card ? cell.drawn.card.paddingInline : 0
            padBlock: cell.drawn && cell.drawn.card ? cell.drawn.card.paddingBlock : 0
            Accessible.name: label

            CardSegment {
                parent: lineRow
                Component.onCompleted: parent = lineRow
                position: cell.slot
                card: cell.drawn ? cell.drawn.card : null
                visible: cell.ownCard
            }

            RowLayout {
                parent: lineRow.fieldHost
                spacing: Translation.values.spacingTight

                Repeater {
                    model: cell.spec.buttons ?? []

                    QQC2.Button {
                        required property var modelData
                        readonly property string nodeId: modelData.id
                        objectName: "settings-action-" + (modelData.key ?? cell.anchor + "-" + modelData.name)
                        enabled: modelData.enabled
                        text: Ui.text(modelData)
                        Accessible.name: text
                        onClicked: cell.controller.press(modelData.id)
                    }
                }
            }
        }
    }

    // The tools the agent may see: one box each, named by the tool.
    Component {
        id: boxPart

        ColumnLayout {
            objectName: "settings-box-" + (cell.node ? (cell.node.key ?? "") : "")
            spacing: Translation.values.spacingTight

            QQC2.Label {
                textFormat: Text.PlainText
                objectName: "settings-box-" + (cell.node ? (cell.node.key ?? "") : "") + "-title"
                Layout.fillWidth: true
                text: Ui.text(cell.node)
                font.weight: Font.DemiBold
                wrapMode: Text.Wrap
            }

            Repeater {
                model: cell.tools.length
                delegate: toolDelegate
            }
        }
    }

    Component {
        id: toolDelegate

        FormCard.FormCheckDelegate {
            id: box
            required property int index
            readonly property var tool: cell.tools[index] ?? null
            readonly property var toolDescription: tool ? (cell.toolDescriptions.find(note => note.key === tool.key) ?? null) : null
            objectName: "settings-tool-" + (tool ? tool.key : "")
            text: tool ? tool.key : ""
            description: Ui.text(toolDescription)
            checked: tool ? tool.checked === true : false
            enabled: tool ? tool.enabled : false
            Accessible.name: text
            onToggled: {
                cell.controller.press(box.tool.id);
                box.checked = Qt.binding(() => box.tool ? box.tool.checked === true : false);
            }
        }
    }

    Component {
        id: foldPart

        // The node is the header and the rows under it: the header takes the top of its room.
        Item {
            readonly property string nodeId: cell.node?.id ?? ""
            implicitWidth: header.implicitWidth
            implicitHeight: header.implicitHeight

            FormDelegateCollapsible {
                id: header
                objectName: "settings-box-" + (cell.node ? (cell.node.key ?? "") : "")
                width: parent.width
                height: collapsed ? parent.height : implicitHeight
                label: Ui.text(cell.node)
                summary: Ui.text(Ui.part(cell.node, "badge"))
                collapsed: cell.node ? cell.node.checked !== true : true
                selfToggle: false
                onClicked: cell.controller.press(cell.node.id)

                ColumnLayout {
                    Repeater {
                        model: cell.tools.length
                        delegate: toolDelegate
                    }
                }
            }
        }
    }

    Component {
        id: actionsPart

        Flow {
            objectName: "settings-actions-" + (cell.node ? (cell.node.key ?? "") : "")
            width: cell.width
            spacing: Translation.values.spacingTight

            Repeater {
                model: cell.node ? cell.node.children.filter(child => child.kind === "Button").length : 0

                FormCard.FormButtonDelegate {
                    required property int index
                    readonly property var actionNode: cell.node.children.filter(child => child.kind === "Button")[index] ?? null
                    readonly property string nodeId: actionNode?.id ?? ""
                    // A search answer and the return of the focus from a sheet find the button by these.
                    objectName: actionNode ? actionNode.id : ""
                    readonly property string searchAnchor: actionNode?.searchAnchor ?? ""
                    function focusControl() { forceActiveFocus(); }
                    enabled: actionNode ? actionNode.enabled : false
                    text: Ui.text(actionNode)
                    Accessible.name: text
                    onClicked: cell.controller.press(actionNode.id)
                }
            }
        }
    }

    // "Drag modifier [Alt] + [Shift]        Edit in Shortcuts >", the first row of the Drag card.
    Component {
        id: modifierPart

        Item {
            id: row
            objectName: "settings-row-" + cell.anchor
            implicitHeight: line.implicitHeight + 2 * padBlock
            height: Math.max(implicitHeight, cell.height)
            readonly property real padInline: cell.drawn && cell.drawn.card ? cell.drawn.card.paddingInline : 0
            readonly property real padBlock: cell.drawn && cell.drawn.card ? cell.drawn.card.paddingBlock : 0

            CardSegment {
                parent: row
                position: cell.slot
                card: cell.drawn ? cell.drawn.card : null
                visible: cell.ownCard
            }

            RowLayout {
                readonly property string nodeId: cell.keys?.id ?? ""
                id: line
                x: row.padInline
                y: row.padBlock
                width: row.width - 2 * row.padInline
                spacing: Translation.values.spacingTight

                QQC2.Label {
                    textFormat: Text.PlainText
                    readonly property string nodeId: Ui.part(cell.keys, "label")?.id ?? ""
                    text: Ui.text(cell.keys ? cell.keys.children.find(child => child.kind === "Info") : null)
                    Accessible.name: text
                }

                Repeater {
                    model: cell.keys ? cell.keys.children.filter(child => child.keycap).map(key => Ui.text(key)) : []

                    RowLayout {
                        required property int index
                        required property string modelData
                        readonly property var cap: cell.drawn.keycap
                        spacing: cap.gap

                        QQC2.Label {
                            textFormat: Text.PlainText
                            readonly property string nodeId: Ui.parts(cell.keys, "join")[index - 1]?.id ?? ""
                            visible: index > 0
                            text: "+"
                            color: Qt.alpha(Ui.textColor, Translation.opacityDescription)
                        }

                        // The key cap the shortcut recorder draws (`kbd`).
                        QQC2.Label {
                            textFormat: Text.PlainText
                            readonly property string nodeId: Ui.parts(cell.keys, "key")[index]?.id ?? ""
                            objectName: "mouse-drag-keycap-" + index
                            text: modelData
                            font.pointSize: Translation.fontPointSizeBody * cap.textPercent / 100
                            font.weight: Font.Medium
                            color: Ui.textColor
                            leftPadding: cap.paddingInline
                            rightPadding: cap.paddingInline
                            topPadding: cap.paddingBlock
                            bottomPadding: cap.paddingBlock
                            background: Rectangle {
                                objectName: "mouse-drag-keycap-face-" + index
                                radius: cap.radius
                                color: Ui.surfaceBackground
                                border.width: cap.borderWidth
                                border.color: Ui.borderColor
                                Rectangle {
                                    objectName: "mouse-drag-keycap-bottom-" + index
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.bottom: parent.bottom
                                    anchors.margins: cap.borderWidth
                                    height: cap.bottomBorderWidth - cap.borderWidth
                                    color: Ui.borderColor
                                }
                            }
                        }
                    }
                }

                Item {
                    Layout.fillWidth: true
                }

                QQC2.ToolButton {
                    readonly property string nodeId: cell.keyLink?.id ?? ""
                    objectName: row.objectName + "-link"
                    text: Ui.text(cell.keyLink)
                    flat: true
                    Accessible.name: text
                    onClicked: cell.controller.press(cell.keyLink.id)
                }

                Kirigami.Icon {
                    source: "go-next"
                    implicitWidth: Kirigami.Units.iconSizes.small
                    implicitHeight: implicitWidth
                }
            }
        }
    }

    // A row a page builds itself: its copy (a title, help lines, a refusal in the failure
    // colour) and the controls, arranged on the axis the row declares.
    Component {
        id: formPart

        Item {
            id: row
            objectName: "settings-row-" + cell.anchor
            implicitHeight: line.implicitHeight + 2 * padBlock
            // The core gives a short row more than its lines take: the card is as high as the row.
            height: Math.max(implicitHeight, cell.height)
            readonly property real padInline: cell.drawn && cell.drawn.card ? cell.drawn.card.paddingInline : 0
            readonly property real padBlock: cell.drawn && cell.drawn.card ? cell.drawn.card.paddingBlock : 0

            CardSegment {
                parent: row
                position: cell.slot
                card: cell.drawn ? cell.drawn.card : null
                visible: cell.ownCard
            }

            GridLayout {
                id: line
                readonly property bool across: cell.node.axis === "horizontal" && !(Ui.compact && cell.node.stack)
                columns: across ? cell.formLead.length + 1 + cell.formControls.length : 1
                x: row.padInline
                y: row.padBlock
                width: row.width - 2 * row.padInline
                columnSpacing: Ui.space(cell.node.gap)
                rowSpacing: Ui.space(cell.node.gap)

                Repeater {
                    model: cell.formLead.length

                    Loader {
                        required property int index
                        readonly property var entry: cell.formLead[index] ?? null
                        Layout.alignment: Ui.alignment(cell.node, line.across)
                        sourceComponent: entry && entry.kind === "Diagram" ? formNode : null
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Translation.values.spacingRowDescription

                    // The model is a count: the delegates stay while the row keeps its lines.
                    Repeater {
                        model: cell.formLines.length

                        QQC2.Label {
                            textFormat: Text.PlainText
                            required property int index
                            readonly property var entry: cell.formLines[index] ?? null
                            // PanelLayout measures the text by this: a row is as high as its lines.
                            readonly property string nodeId: entry?.id ?? ""
                            readonly property bool help: entry !== null && entry.kind === "Note"
                            objectName: row.objectName + "-" + (entry ? entry.name : "")
                            Layout.fillWidth: true
                            text: Ui.text(entry)
                            wrapMode: Text.Wrap
                            font: help ? Kirigami.Theme.smallFont : Kirigami.Theme.defaultFont
                            color: entry && entry.level === "failure" ? Kirigami.Theme.negativeTextColor : (help ? Ui.mutedText : Ui.textColor)
                            Accessible.name: text
                        }
                    }
                }

                Repeater {
                    model: cell.formControls.length

                    FormControl {
                        required property int index
                        entry: cell.formControls[index] ?? null
                        Layout.alignment: Ui.alignment(cell.node, line.across)
                    }
                }
            }
        }
    }

    component FormControl: Loader {
        required property var entry
        readonly property Component controlComponent: {
            switch (entry?.kind) {
            case "TextField": return formField;
            case "Switch": return formSwitch;
            case "Button": return formButton;
            case "Group": return formGroup;
            case "ShortcutRecorder": return formRecorder;
            case "Note": return formNote;
            default: return null;
            }
        }

        visible: sourceComponent !== null
        sourceComponent: controlComponent
    }

    Component {
        id: formGroup

        GridLayout {
            readonly property var group: parent.entry
            readonly property bool across: group.axis === "horizontal" && !(Ui.compact && group.stack)
            columns: across ? Math.max(1, group.children.length) : 1
            columnSpacing: Ui.space(group.gap)
            rowSpacing: Ui.space(group.gap)

            Repeater {
                model: group.children.length

                FormControl {
                    required property int index
                    entry: group.children[index] ?? null
                    // A note takes a line of its own and never widens the controls.
                    readonly property bool note: entry?.kind === "Note"
                    Layout.columnSpan: note ? columns : 1
                    Layout.fillWidth: note
                    Layout.preferredWidth: note ? 0 : -1
                    Layout.alignment: Ui.alignment(group, across)
                }
            }
        }
    }

    Component {
        id: formRecorder

        RecorderControl {
            node: parent ? parent.entry : null
            name: "settings-row-" + cell.anchor + "-" + (node ? node.name : "")
            subject: Ui.text(cell.formLines[0] ?? null)
            controller: cell.controller
        }
    }

    Component {
        id: formNote

        QQC2.Label {
            readonly property var entry: parent ? parent.entry : null
            readonly property string nodeId: entry?.id ?? ""
            textFormat: Text.PlainText
            objectName: "settings-row-" + cell.anchor + "-" + (entry ? entry.name : "")
            text: Ui.text(entry)
            wrapMode: Text.Wrap
            font: Kirigami.Theme.smallFont
            color: entry && entry.level === "failure" ? Kirigami.Theme.negativeTextColor : Ui.mutedText
            Accessible.name: text
        }
    }

    // A node of a form row drawn by its kind, as a block with no form row draws it.
    Component {
        id: formNode

        TreeNodeView {
            node: parent ? parent.entry : null
            controller: cell.controller
        }
    }

    // A button that stands on the page, at its start.
    Component {
        id: plainButtonPart

        Item {
            implicitHeight: plain.implicitHeight

            QQC2.Button {
                id: plain
                readonly property string nodeId: cell.node?.id ?? ""
                objectName: "settings-button-" + cell.anchor
                text: Ui.text(cell.node)
                enabled: cell.node ? cell.node.enabled : false
                Accessible.name: text
                onClicked: cell.controller.press(cell.node.id)
            }
        }
    }

    Component {
        id: formButton

        QQC2.Button {
            readonly property var entry: parent ? parent.entry : null
            readonly property string nodeId: entry?.id ?? ""
            objectName: "settings-row-" + cell.anchor + "-" + (entry ? entry.name : "")
            text: Ui.text(entry)
            enabled: entry ? entry.enabled : false
            highlighted: entry ? entry.prominent === true : false
            icon.name: entry && entry.link ? "go-next" : ""
            Accessible.name: text
            onClicked: cell.controller.press(entry.id)
        }
    }

    Component {
        id: formSwitch

        QQC2.Switch {
            id: toggle
            readonly property var entry: parent ? parent.entry : null
            readonly property string nodeId: entry?.id ?? ""
            objectName: "settings-row-" + cell.anchor + "-" + (entry ? entry.name : "")
            checked: entry ? entry.checked === true : false
            enabled: entry ? entry.enabled : false
            Accessible.name: Ui.text(cell.formLines[0] ?? null)
            onToggled: {
                cell.controller.toggle(toggle.entry.id, toggle.checked);
                toggle.checked = Qt.binding(() => toggle.entry ? toggle.entry.checked === true : false);
            }
        }
    }

    Component {
        id: formField

        QQC2.TextField {
            id: field
            readonly property var entry: parent ? parent.entry : null
            readonly property string value: entry ? (entry.value ?? "") : ""
            readonly property string nodeId: entry?.id ?? ""
            objectName: "settings-row-" + cell.anchor + "-" + (entry ? entry.name : "")
            enabled: entry ? entry.enabled : false
            Accessible.name: entry ? (entry.accessibleName ?? "") : ""
            // The field keeps its own caret: the tree's text only replaces it when it differs.
            onValueChanged: {
                if (field.text !== field.value)
                    field.text = field.value;
            }
            Component.onCompleted: field.text = field.value
            onTextEdited: cell.controller.edit(field.entry.id, field.text)
        }
    }

    Component {
        id: switchPart

        SwitchRow {
            id: row
            objectName: "settings-row-" + cell.anchor
            label: Ui.text(cell.heading) || Ui.text(cell.node)
            description: Ui.text(cell.description)
            enabled: cell.control.enabled
            compact: cell.control.compact === true
            card: cell.cards
            padInline: cell.drawn && cell.drawn.card ? cell.drawn.card.paddingInline : 0
            padBlock: cell.drawn && cell.drawn.card ? cell.drawn.card.paddingBlock : 0
            flow: cell.cards
            formRow: !cell.cards
            sideHelp: true
            descriptionNodeId: cell.described ? cell.description.id : ""
            descriptionProbeNodeId: cell.descriptionProbeId
            controlNodeId: cell.described ? cell.control.id : ""
            titleNodeId: cell.described ? cell.node.id + "#title" : ""
            checked: cell.control.checked === true
            status: cell.failed ? Kirigami.MessageType.Error : Kirigami.MessageType.Information
            statusMessage: Ui.text(cell.refusal)
            Accessible.name: label
            Accessible.description: cell.spoken

            CardSegment {
                parent: row
                Component.onCompleted: parent = row
                position: cell.slot
                card: cell.drawn ? cell.drawn.card : null
                visible: cell.ownCard
            }

            // The picture of a Mouse option, before its title.
            RowDiagram {
                readonly property string nodeId: cell.described && cell.diagram ? cell.diagram.id : ""
                objectName: row.objectName + "-diagram"
                parent: row.leadingHost
                shapes: cell.diagram ? (cell.diagram.diagram ?? "") : ""
                description: Ui.text(cell.diagram)
            }

            onToggled: {
                cell.controller.toggle(cell.control.id, checked);
                checked = Qt.binding(() => cell.control.checked === true);
            }
        }
    }

    Component {
        id: numberPart

        NumberRow {
            id: row
            objectName: "settings-row-" + cell.anchor
            label: Ui.text(cell.node)
            description: Ui.text(cell.description)
            enabled: cell.control.enabled
            from: cell.control.number ? cell.control.number.low : 0
            to: cell.control.number ? cell.control.number.high : 0
            value: cell.control.number ? cell.control.number.value : 0
            unit: Ui.text(cell.unit)
            unitObjectName: row.objectName + "-unit"
            status: cell.failed ? Kirigami.MessageType.Error : Kirigami.MessageType.Information
            statusMessage: Ui.text(cell.refusal)
            flow: cell.cards
            formRow: !cell.cards
            descriptionNodeId: cell.described ? cell.description.id : ""
            descriptionProbeNodeId: cell.descriptionProbeId
            controlNodeId: cell.described ? cell.control.id : ""
            unitNodeId: cell.described && cell.unit ? cell.unit.id : ""
            spokenName: cell.unit ? label : (cell.control.accessibleName || label)
            Accessible.name: label
            Accessible.description: cell.failed ? statusMessage : cell.spoken

            // Emitted on Enter and on focus loss, never on every key.
            onValueModified: {
                cell.controller.number(cell.control.id, value);
                value = Qt.binding(() => cell.control.number ? cell.control.number.value : 0);
            }

            // What the box shows: the text of the page the reader typed, else the confirmed value.
            typed: cell.control.number ? (cell.control.number.draft ?? String(cell.control.number.value)) : ""
            // Enter and focus loss send the typed text; the page decides on it.
            onTextEdited: text => cell.controller.edit(cell.control.id, text)
            onEscaped: cell.sendEscape(row)
        }
    }

    Component {
        id: colorPart

        ColorRow {
            id: row
            objectName: "settings-row-" + cell.anchor
            label: Ui.text(cell.node)
            description: Ui.text(cell.description)
            enabled: cell.control.enabled
            value: cell.control.value ?? ""
            flow: cell.cards
            formRow: !cell.cards
            descriptionNodeId: cell.described ? cell.description.id : ""
            descriptionProbeNodeId: cell.descriptionProbeId
            controlNodeId: cell.described ? cell.control.id : ""
            status: cell.failed ? Kirigami.MessageType.Error : Kirigami.MessageType.Information
            statusMessage: Ui.text(cell.refusal)
            Accessible.name: label
            Accessible.description: cell.failed ? statusMessage : cell.spoken
            onEscaped: cell.sendEscape(row)

            // The pick is a text of the page, as the edit of an entry is.
            onPicked: hex => cell.controller.edit(cell.control.id, hex)
        }
    }

    Component {
        id: entryPart

        EntryRow {
            id: row
            objectName: "settings-row-" + cell.anchor
            label: Ui.text(cell.node)
            description: Ui.text(cell.description)
            enabled: cell.control.enabled
            text: cell.control.value ?? ""
            unit: Ui.text(cell.unit)
            unitObjectName: row.objectName + "-unit"
            boxMaximumWidth: cell.control.maxWidth ? Ui.measure(cell.control.maxWidth) : Number.POSITIVE_INFINITY
            status: cell.failed ? Kirigami.MessageType.Error : Kirigami.MessageType.Information
            statusMessage: Ui.text(cell.refusal)
            flow: cell.cards
            formRow: !cell.cards
            descriptionNodeId: cell.described ? cell.description.id : ""
            descriptionProbeNodeId: cell.descriptionProbeId
            controlNodeId: cell.described ? cell.control.id : ""
            unitNodeId: cell.described && cell.unit ? cell.unit.id : ""
            Accessible.name: label
            Accessible.description: cell.failed ? statusMessage : cell.spoken

            // Enter and focus loss both end the edit; the row commits once per edit.
            onEditingFinished: {
                cell.controller.edit(cell.control.id, text);
                text = Qt.binding(() => cell.control.value ?? "");
            }

            onEscaped: {
                cell.sendEscape(row);
                text = Qt.binding(() => cell.control.value ?? "");
            }
        }
    }

    // The command an agent is configured with: read-only monospace text on the field's
    // background and the button the page declares beside it, which copies it.
    Component {
        id: commandPart

        FieldRow {
            id: row
            objectName: "settings-row-" + cell.anchor
            label: Ui.text(cell.node)
            description: Ui.text(cell.description)
            stacked: true
            fillField: true
            formRow: !cell.cards
            // The row is not clicked and not focused: the text and the button are.
            background: null
            focusPolicy: Qt.NoFocus
            Accessible.name: label
            Accessible.description: cell.spoken

            ColumnLayout {
                parent: row.fieldHost
                Layout.fillWidth: true
                spacing: Translation.values.spacingRelated

                // The strip's label sits over its segments, so the two read as one control.
                Kirigami.Heading {
                    textFormat: Text.PlainText
                    objectName: row.objectName + "-format-label"
                    visible: cell.formats.length > 0
                    Layout.fillWidth: true
                    level: Ui.heading(Ui.part(cell.node, "format"))
                    wrapMode: Text.Wrap
                    text: Ui.text(Ui.part(cell.node, "format"))
                    Accessible.role: Accessible.Heading
                }

                Rectangle {
                    objectName: row.objectName + "-format"
                    visible: cell.formats.length > 0
                    Layout.fillWidth: true
                    implicitHeight: formatRow.implicitHeight + 2 * Translation.measureControlBorder
                    color: Ui.surfaceBackground
                    radius: Translation.measureControlRadius
                    border.width: Translation.measureControlBorder
                    border.color: Ui.borderColor

                    Row {
                        id: formatRow
                        x: Translation.measureControlBorder
                        y: Translation.measureControlBorder

                        Repeater {
                            model: cell.formats.length

                            QQC2.Button {
                                required property int index
                                readonly property var chip: cell.formats[index] ?? null
                                objectName: row.objectName + "-format-" + (chip ? chip.key : "")
                                flat: true
                                checkable: true
                                checked: chip ? chip.checked === true : false
                                text: Ui.text(chip)
                                background: Rectangle {
                                    radius: Translation.measureControlRadius
                                    color: parent.checked ? Qt.alpha(Ui.accentColor, Translation.opacityChipOnFill) : "transparent"
                                    border.width: parent.checked ? Translation.measureControlBorder : 0
                                    border.color: Ui.accentColor
                                }
                                Accessible.name: text
                                onClicked: cell.controller.press(chip.id)
                            }
                        }
                    }
                }

                RowLayout {
                    spacing: Translation.values.spacingTight

                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: row.objectName + "-command"
                        Layout.fillWidth: true
                        text: cell.command ? (cell.command.value ?? "") : (cell.control ? (cell.control.value ?? "") : "")
                        font.family: "monospace"
                        wrapMode: Text.WrapAnywhere
                        padding: Translation.values.spacingTight
                        background: Rectangle {
                            color: Ui.surfaceBackground
                            radius: Translation.measureControlRadius
                        }
                    }

                    QQC2.Button {
                        id: copyButton
                        objectName: row.objectName + "-copy"
                        visible: cell.copy !== null
                        icon.name: cell.copy ? Ui.symbol(cell.copy.symbol) : ""
                        text: Ui.text(cell.copy)
                        // The prototype's dark field (`--field`), with the hover and press of
                        // `OutlineButton`. In light the face is the theme's own, untouched.
                        readonly property bool darkish: !!(QQC2.ApplicationWindow.window && QQC2.ApplicationWindow.window.dark)
                        readonly property color copyFace: copyButton.down ? Ui.controlPressedDark : copyButton.hovered ? Ui.controlHoverDark : Ui.surfaceDark
                        palette.button: darkish ? copyFace : Kirigami.Theme.backgroundColor
                        // The ring wraps the button, naming its parent as the rows' controls
                        // name `fieldHost`; the property names the ring, as the selector's does.
                        PrototypeOutline {
                            id: copyOutline
                            parent: copyButton
                        }
                        readonly property Item ring: copyOutline
                        // A button inside a button-role row is not named by its text to a reader.
                        Accessible.name: text
                        // The core answers the press with the text to copy; the bridge copies it.
                        onClicked: cell.controller.press(cell.copy.id)
                    }
                }
            }
        }
    }

    Component {
        id: choicePart

        ChoiceRow {
            id: row
            objectName: "settings-row-" + cell.anchor
            label: Ui.text(cell.node)
            description: Ui.text(cell.description)
            flow: cell.cards
            formRow: !cell.cards
            descriptionNodeId: cell.described ? cell.description.id : ""
            descriptionProbeNodeId: cell.descriptionProbeId
            controlNodeId: cell.described ? cell.choice.id : ""
            help: Ui.text(Ui.part(cell.control, "help"))
            enabled: cell.choice.enabled
            textRole: "text"
            model: cell.choice.options.map(option => ({ text: option.text }))
            selected: cell.choice.selected ?? -1
            Accessible.name: label
            Accessible.description: cell.spoken

            onActivated: position => cell.controller.choose(cell.choice.id, position)
        }
    }

    // A choice of two or three, where the options stay in view: one radio button each,
    // under the title, with the help the tree gives it.
    Component {
        id: radioPart

        RadioRow {
            nodeId: cell.control?.id ?? ""
            titleNodeId: Ui.part(cell.control, "title")?.id ?? ""
            optionNodes: cell.options
            id: row
            objectName: "settings-row-" + cell.anchor
            title: Ui.text(Ui.part(cell.control, "title")) || Ui.text(cell.node)
            description: Ui.text(cell.description)
            spoken: cell.spoken
            options: cell.options.map(option => Ui.text(Ui.part(option, "radio")))
            descriptions: cell.options.map(option => Ui.text(Ui.part(option, "help")))
            selected: cell.options.findIndex(option => Ui.part(option, "radio").checked === true)
            enabled: cell.control.enabled
            // The scope of the tools sits in a box of its own.
            boxed: cell.node.boxed === true

            onChosen: position => cell.controller.toggle(Ui.part(cell.options[position], "radio").id, true)

            Loader {
                parent: row.footerHost
                width: parent ? parent.width : 0
                active: cell.footerGroup !== null
                sourceComponent: Flow {
                    readonly property string nodeId: cell.footerGroup?.id ?? ""
                    id: footerItem
                    readonly property var buttonNode: Ui.part(cell.footerGroup, "control")
                    readonly property var noteNode: Ui.part(cell.footerGroup, "description")
                    signal clicked()

                    objectName: "settings-row-" + (cell.footerGroup ? (cell.footerGroup.key ?? "") : "")
                    width: parent ? parent.width : 0
                    spacing: Translation.values.spacingOptionColumn
                    padding: 0
                    topPadding: 0
                    onClicked: {
                        if (buttonNode)
                            cell.controller.press(buttonNode.id);
                    }

                    QQC2.Button {
                        readonly property string nodeId: footerItem.buttonNode?.id ?? ""
                        id: footerButton

                        objectName: footerItem.objectName + ".button"
                        text: Ui.text(footerItem.buttonNode)
                        enabled: footerItem.buttonNode ? footerItem.buttonNode.enabled : false
                        // `.btn`, as `ButtonRow` draws it.
                        font.pointSize: Translation.fontPointSizeBody
                        implicitHeight: Translation.values.measureControlHeight
                        Accessible.name: text
                        background: Rectangle {
                            implicitHeight: Translation.values.measureControlHeight
                            radius: Translation.measureControlRadius
                            color: Kirigami.Theme.backgroundColor
                            border.width: Translation.measureControlBorder
                            border.color: footerButton.hovered ? Ui.accentColor : Ui.borderColor
                        }
                        opacity: enabled ? 1 : Translation.opacityDisabled
                        onClicked: footerItem.clicked()
                    }

                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: footerItem.noteNode?.id ?? ""
                        // In the compact window the note takes its own line, as the prototype's does.
                        width: Ui.compact ? footerItem.width : Math.min(implicitWidth, Math.max(0, footerItem.width))
                        text: Ui.text(footerItem.noteNode)
                        wrapMode: Text.Wrap
                        font: Kirigami.Theme.smallFont
                        color: Ui.mutedText
                        Accessible.name: text
                    }
                }
            }
        }
    }

    // "Test notice: [Test]": the title as the label and the action on the button.
    Component {
        id: buttonPart

        ButtonRow {
            id: row
            objectName: "settings-row-" + cell.anchor
            drawn: cell.drawn
            label: Ui.text(cell.heading) || Ui.text(cell.node)
            buttonText: cell.model.actions[cell.anchor] || Ui.text(cell.control) || Ui.text(cell.node)
            link: cell.control.link === true || cell.control.symbol === "disclosure" || cell.control.kind === "Link"
            text: buttonText
            description: Ui.text(cell.description)
            enabled: cell.control.enabled
            card: cell.cards
            flow: cell.cards
            formRow: !cell.cards
            sideHelp: cell.heading === null
            ownCard: cell.ownCard
            leftPadding: ownCard && cell.drawn && cell.drawn.card ? cell.drawn.card.paddingInline : 0
            rightPadding: ownCard && cell.drawn && cell.drawn.card ? cell.drawn.card.paddingInline : 0
            topPadding: ownCard && cell.drawn && cell.drawn.card ? cell.drawn.card.paddingBlock : formRow ? Ui.formRowPadding : 0
            bottomPadding: ownCard && cell.drawn && cell.drawn.card ? cell.drawn.card.paddingBlock : formRow ? Ui.formRowPadding : 0
            descriptionNodeId: cell.described ? cell.description.id : ""
            descriptionProbeNodeId: cell.descriptionProbeId
            controlNodeId: cell.described ? cell.control.id : ""
            titleNodeId: cell.described ? cell.node.id + "#title" : ""
            Accessible.name: label
            Accessible.description: cell.spoken

            CardSegment {
                parent: row
                Component.onCompleted: parent = row
                position: cell.slot
                card: cell.drawn ? cell.drawn.card : null
                visible: cell.ownCard
            }

            onClicked: cell.controller.press(cell.control.id)
        }
    }
}
