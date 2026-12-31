// SPDX-License-Identifier: GPL-3.0-or-later
// RuleRow.qml
// One rule of either list of the Rules page: its sentence with its chips, then its buttons
// and its switch. The card the row sits in, the values of the page and the controller that
// changes the rule are the ones the page hands over; the row draws the nodes it is given and
// tells the controller what the reader did to one.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Item {
    readonly property string nodeId: modelData.id
    readonly property bool placesItself: true
    // What takes the focus that the core sends to the row.
    readonly property Item focusTarget: sentence
    id: line
    required property var modelData
    required property int index
    required property string group
    // The values the page drew the card with, and the compact form of the window.
    required property var drawn
    required property bool compact
    // The controller that changes the rule.
    required property var controller
    required property var orderReasons
    // The reader asked for the editor of the rule.
    signal editAsked()

    readonly property var controlsNode: Ui.part(modelData, "controls")
    readonly property var earlier: Ui.part(controlsNode, "move-earlier") ?? Ui.part(modelData, "move-earlier")
    readonly property var later: Ui.part(controlsNode, "move-later") ?? Ui.part(modelData, "move-later")
    readonly property var enabledSwitch: Ui.part(controlsNode, "enabled") ?? Ui.part(modelData, "enabled")
    readonly property var editButton: Ui.part(controlsNode, "edit") ?? Ui.part(modelData, "edit")
    readonly property var removeButton: Ui.part(controlsNode, "remove") ?? Ui.part(modelData, "remove")

    readonly property var copyGroup: Ui.part(modelData, "copy")
    readonly property var wordsGroup: Ui.part(copyGroup, "words")
    readonly property var whenGroup: Ui.part(wordsGroup, "when")
    readonly property var appNode: Ui.part(whenGroup, "app")
    readonly property var conditionNode: Ui.part(whenGroup, "condition")
    readonly property var patternNode: Ui.part(whenGroup, "pattern")
    readonly property var beforeNode: Ui.part(whenGroup, "before")
    readonly property var afterNode: Ui.part(whenGroup, "after")
    readonly property var arrowNode: Ui.part(wordsGroup, "arrow")
    readonly property var effectNode: Ui.part(wordsGroup, "effect")
    readonly property var tagNode: Ui.part(wordsGroup, "tag")
    readonly property var iconNode: Ui.part(copyGroup, "icon")
    readonly property var gripNode: Ui.part(copyGroup, "grip")
    // Why the rule does nothing, one note for each reason; empty while it applies.
    readonly property var warnings: modelData ? modelData.children.filter(child => child.kind === "Note") : []
    readonly property var chips: tagNode ? [tagNode] : Ui.parts(modelData, "chip")
    readonly property string ruleText: {
        if (appNode) {
            let s = Ui.text(appNode);
            if (conditionNode) {
                // The catalog text already opens with the one " · "; only the space is the row's.
                s += " " + Ui.text(conditionNode);
            } else if (patternNode) {
                if (beforeNode)
                    s += " " + Ui.text(beforeNode);
                s += " " + Ui.text(patternNode);
                if (afterNode)
                    s += " " + Ui.text(afterNode);
            }
            return s.trim();
        }
        return Ui.text(line.modelData);
    }
    readonly property string base: "rules-" + group + "-"
    objectName: base + "line-" + index
    Layout.fillWidth: true
    // The row measures its content (47.25px); a wrapped sentence still grows it. The drawn values
    // arrive with the model; before that the row has no least height.
    implicitHeight: Math.max(grid.implicitHeight + 2 * pad, drawn ? drawn.ruleRow.minHeight : 0)
    // The wide row is its 47.25px minimum with the content centred; the stacked row keeps its padding.
    readonly property real pad: compact ? Translation.values.spacingRowPadV : 0

    // the rows of one list are one card, drawn with the card values of tessera-ui.
    CardSegment {
        position: line.modelData.position
        card: line.drawn ? line.drawn.card : null
    }

    // The row takes the row the reader drops on it: the dropped row lands here.
    DropArea {
        anchors.fill: parent
        onDropped: drop => {
            const dragged = drop.source;
            if (!dragged || !line.controller.acceptsRowDrop(dragged === line, dragged.group ?? "", line.group, !!dragged.earlier, !!dragged.later))
                return;
            line.controller.dropOnto(dragged.nodeId, line.nodeId);
        }
    }

    // Core declares both sequences and moves the rule, or says why it stays.
    Shortcut {
        enabled: line.earlier !== null && line.later !== null
        sequence: line.controller.moveOrderUpShortcut()
        context: Qt.WidgetWithChildrenShortcut
        onActivated: line.controller.moveOrderUp(line.nodeId)
    }
    Shortcut {
        enabled: line.earlier !== null && line.later !== null
        sequence: line.controller.moveOrderDownShortcut()
        context: Qt.WidgetWithChildrenShortcut
        onActivated: line.controller.moveOrderDown(line.nodeId)
    }

    // One pill of a row: the mark of a regular expression and what the rule does (tinted).
    component RulePill: Rectangle {
        id: pill
        // The node whose text the pill draws.
        property var node: null
        property alias text: pillLabel.text
        property color tone: Ui.textColor
        property bool tinted: false
        // The glyph the core's symbol of the chip maps to; a chip without one draws its text.
        property var art: null
        property string symbol: ""
        readonly property bool marked: !!art || Ui.themedSymbol(symbol) !== ""
        readonly property var chip: line.drawn ? line.drawn.chip : null
        radius: StyleCatalog.rulePillRadius(height)
        color: tinted ? Qt.alpha(tone, Translation.values.opacityPillOutline) : "transparent"
        border.width: StyleCatalog.rulePillBorder(tinted, marked, chip ? chip.borderWidth : 0)
        border.color: Qt.alpha(tone, Translation.opacityDescription)
            implicitWidth: marked ? Translation.iconSmall : pillLabel.implicitWidth + 2 * (chip ? chip.paddingInline : 0)
            implicitHeight: marked ? Translation.iconSmall : pillLabel.implicitHeight + 2 * (chip ? chip.paddingBlock : 0)
        Accessible.ignored: true

        SymbolIcon {
            visible: pill.marked
            anchors.fill: parent
            art: pill.art
            symbol: pill.symbol
            themedColor: Ui.textColor
            opacity: Ui.mutedText.a
            Accessible.ignored: true
        }
        QQC2.Label {
            textFormat: Text.PlainText
            id: pillLabel
            objectName: pill.objectName + "-text"
            visible: !pill.marked
            anchors.centerIn: parent
            font.pointSize: pill.tinted ? Translation.fontPointSizeEffect : Translation.fontPointSizeTag
            font.weight: Ui.weight(pill.node)
            color: pill.tinted ? Translation.stateText(pill.tone, Qt.tint(Translation.colorWindowBackground, pill.color)) : pill.tone
            Accessible.ignored: true
        }
    }

    GridLayout {
        id: grid
        objectName: line.base + "grid-" + line.index
        anchors.fill: parent
        anchors.leftMargin: line.drawn ? line.drawn.card.paddingInline : 0
        anchors.rightMargin: line.drawn ? line.drawn.card.paddingInline : 0
        anchors.topMargin: line.pad
        anchors.bottomMargin: line.pad
        // The row stacks in the compact form when the node declares its stack.
        columns: line.compact && line.modelData.stack ? 1 : 2
        columnSpacing: Translation.values.spacingTight
        rowSpacing: Translation.values.spacingTight

        // The rule as one sentence, which the screen reader reads and the tests read back; a
        // rule that is off stays listed, dimmed.
        QQC2.ItemDelegate {
            id: sentence
            objectName: line.base + "row-" + line.index
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            padding: 0
            // The card segment behind is the row's surface; the delegate's own fill would cover it.
            background: null
            focusPolicy: Qt.StrongFocus
            // The sequences the core declares, also when a key event reaches the row itself (no
            // shortcut map in between): the same moves, by the same sequences.
            Keys.onPressed: event => {
                if (line.earlier === null || line.later === null)
                    return;
                const arrow = event.key === Qt.Key_Up ? "Up" : event.key === Qt.Key_Down ? "Down" : "";
                if (arrow === "")
                    return;
                const held = (event.modifiers & Qt.ControlModifier ? "Ctrl+" : "")
                    + (event.modifiers & Qt.ShiftModifier ? "Shift+" : "")
                    + (event.modifiers & Qt.AltModifier ? "Alt+" : "")
                    + (event.modifiers & Qt.MetaModifier ? "Meta+" : "") + arrow;
                if (held === line.controller.moveOrderUpShortcut()) {
                    line.controller.moveOrderUp(line.nodeId);
                    event.accepted = true;
                } else if (held === line.controller.moveOrderDownShortcut()) {
                    line.controller.moveOrderDown(line.nodeId);
                    event.accepted = true;
                }
            }
            opacity: ((line.copyGroup && line.copyGroup.dimmed) || line.modelData.dimmed) && line.drawn ? line.drawn.dimmedOpacity : 1.0
            Accessible.name: line.modelData.accessibleName || Ui.text(line.modelData) || line.ruleText
            Accessible.description: line.warnings.map(note => Ui.text(note)).join(" ")
            readonly property string accessibleLabel: Accessible.name
            contentItem: RowLayout {
                spacing: Translation.values.spacingRowPadH

                // The handle and the place of an area rule.
                Item {
                    visible: line.gripNode !== null
                    Layout.preferredWidth: Translation.iconSmall
                    Layout.preferredHeight: Translation.iconSmall
                    SymbolIcon {
                        id: grip
                        objectName: line.base + "grip-" + line.index
                        // Sized, not anchored: the drag moves the grip and resets it home after.
                        // A theme without the Breeze handle draws the freedesktop one, not a blank.
                        opacity: Translation.opacityDescription
                        Accessible.ignored: true
                        // The drag is driven here, not bound: the move happens only on Drag.drop().
                        Drag.source: line
                        Drag.hotSpot.x: width / 2
                        Drag.hotSpot.y: height / 2
                        DragHandler {
                            onActiveChanged: {
                                if (active) {
                                    grip.Drag.active = true;
                                } else {
                                    grip.Drag.drop();
                                    grip.Drag.active = false;
                                    Qt.callLater(() => {
                                        if (grip) {
                                            grip.x = 0;
                                            grip.y = 0;
                                        }
                                    });
                                }
                            }
                        }
                        width: parent.width
                        height: parent.height
                        art: line.gripNode?.symbolArt ?? null
                        symbol: line.gripNode?.symbol ?? ""
                    }
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: line.base + "place-" + line.index
                    visible: line.gripNode !== null
                    Layout.preferredWidth: Translation.measureOrdinalWidth
                    horizontalAlignment: Text.AlignHCenter
                    font.weight: Ui.weight(Ui.part(line.gripNode, "place"))
                    color: Ui.mutedText
                    text: Ui.text(Ui.part(line.gripNode, "place"))
                    Accessible.ignored: true
                }
                // The glyph of the application's kind on a tinted tile.
                Rectangle {
                    objectName: line.base + "tile-" + line.index
                    visible: line.iconNode !== null
                    Layout.preferredWidth: ShellActions.ruleTileSize(Translation.iconLarge, Translation.values.spacingTight)
                    Layout.preferredHeight: ShellActions.ruleTileSize(Translation.iconLarge, Translation.values.spacingTight)
                    Layout.alignment: Qt.AlignVCenter
                    radius: Translation.measureControlRadius
                    color: Qt.alpha(Translation[Translation.values.ruleTileTint], Translation.values.opacityPillOutline) // state-color: non-text
                    Accessible.ignored: true

                    SymbolIcon {
                        objectName: line.base + "icon-" + line.index
                        anchors.centerIn: parent
                        Accessible.ignored: true
                        art: line.iconNode?.symbolArt ?? null
                        symbol: line.iconNode?.symbol ?? ""
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    spacing: Translation.values.spacingTight

                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: line.base + "app-" + line.index
                        visible: line.appNode !== null
                        width: Math.min(implicitWidth, parent.width)
                        wrapMode: Text.Wrap
                        font.weight: Ui.weight(line.appNode)
                        text: Ui.text(line.appNode)
                        Accessible.ignored: true
                    }
                    // What the rule reaches: the catalog text opens with the one " · ".
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: line.base + "text-" + line.index
                        readonly property string said: Ui.text(line.conditionNode ?? line.beforeNode)
                        visible: said !== ""
                        width: Math.min(implicitWidth, parent.width)
                        wrapMode: Text.Wrap
                        color: Ui.mutedText
                        text: said
                        Accessible.ignored: true
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: line.base + "pattern-" + line.index
                        visible: line.patternNode !== null
                        width: Math.min(implicitWidth, parent.width)
                        wrapMode: Text.WrapAnywhere
                        font: Translation.fontFixedWidth
                        text: Ui.text(line.patternNode)
                        Accessible.ignored: true
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: line.base + "after-" + line.index
                        visible: line.afterNode !== null
                        color: Ui.mutedText
                        text: Ui.text(line.afterNode)
                        Accessible.ignored: true
                    }
                    Repeater {
                        model: line.chips
                        RulePill {
                            required property var modelData
                            objectName: line.base + "chip-" + (modelData.key || "regex") + "-" + line.index
                            node: modelData
                            text: Ui.text(modelData) || modelData.accessibleName || ""
                            art: modelData.symbolArt ?? null
                            symbol: modelData.symbol ?? ""
                        }
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        visible: line.arrowNode !== null
                        text: Ui.text(line.arrowNode)
                        Accessible.ignored: true
                    }
                    RulePill {
                        objectName: line.base + "effect-" + line.index
                        node: line.effectNode
                        visible: line.effectNode !== null
                        tinted: true
                        tone: Kirigami.Theme.positiveTextColor
                        text: Ui.text(line.effectNode)
                    }
                    // Why a move of the rule is off: its button says it to a reader.
                    Repeater {
                        model: line.orderReasons
                        QQC2.Label {
                            textFormat: Text.PlainText
                            required property string modelData
                            objectName: line.base + modelData + "-" + line.index
                            visible: text !== ""
                            width: Math.min(implicitWidth, parent ? parent.width : 0)
                            wrapMode: Text.Wrap
                            color: Ui.mutedText
                            text: Ui.text(Ui.part(line.wordsGroup, modelData))
                            Accessible.ignored: true
                        }
                    }
                    // Each warning takes a line of its own under the words.
                    Repeater {
                        model: line.warnings
                        Row {
                            id: warning
                            required property var modelData
                            width: parent ? parent.width : 0
                            spacing: Translation.values.spacingTight
                            SymbolIcon {
                                Accessible.ignored: true
                                art: warning.modelData.symbolArt ?? null
                                symbol: warning.modelData.symbol ?? ""
                            }
                            QQC2.Label {
                                objectName: line.base + warning.modelData.name + "-" + line.index
                                width: parent.width - Translation.iconSmall - parent.spacing
                                wrapMode: Text.Wrap
                                text: Ui.text(warning.modelData)
                                Accessible.ignored: true
                            }
                        }
                    }
                }
            }
        }

        // The order, the switch, the editor and the removal: one column at the end of every row.
        RowLayout {
            id: controls
            Layout.alignment: line.compact ? Qt.AlignLeft : Qt.AlignRight
            Layout.leftMargin: line.compact && line.controlsNode && line.controlsNode.pad ? Ui.space(line.controlsNode.pad) : 0
            spacing: Ui.space(line.controlsNode ? line.controlsNode.gap : "tight")

            QQC2.ToolButton {
                objectName: line.base + "move-earlier-" + line.index
                visible: line.earlier !== null
                Layout.preferredWidth: Translation.values.controlRegular
                Layout.preferredHeight: Translation.values.measureControlHeight
                enabled: line.earlier ? line.earlier.enabled : false
                readonly property string readerName: line.earlier && line.earlier.accessibleName ? line.earlier.accessibleName : text
                icon.source: Ui.symbolSource(line.earlier?.symbolArt, Ui.dark, Screen.devicePixelRatio)
                icon.color: "transparent"
                icon.width: Translation.iconSmall
                icon.height: Translation.iconSmall
                display: QQC2.AbstractButton.IconOnly
                text: Ui.text(line.earlier)
                Accessible.name: readerName
                Accessible.description: Ui.spoken(line.earlier)
                QQC2.ToolTip.text: readerName
                QQC2.ToolTip.visible: hovered
                onClicked: line.controller.press(line.earlier.id)
            }
            QQC2.ToolButton {
                objectName: line.base + "move-later-" + line.index
                visible: line.later !== null
                Layout.preferredWidth: Translation.values.controlRegular
                Layout.preferredHeight: Translation.values.measureControlHeight
                enabled: line.later ? line.later.enabled : false
                readonly property string readerName: line.later && line.later.accessibleName ? line.later.accessibleName : text
                icon.source: Ui.symbolSource(line.later?.symbolArt, Ui.dark, Screen.devicePixelRatio)
                icon.color: "transparent"
                icon.width: Translation.iconSmall
                icon.height: Translation.iconSmall
                display: QQC2.AbstractButton.IconOnly
                text: Ui.text(line.later)
                Accessible.name: readerName
                Accessible.description: Ui.spoken(line.later)
                QQC2.ToolTip.text: readerName
                QQC2.ToolTip.visible: hovered
                onClicked: line.controller.press(line.later.id)
            }
            // A list with no order keeps the room of the two moves, so every switch stands in one column.
            Item {
                readonly property size space: line.controller.unorderedMoveSpace(line.earlier !== null, !line.compact, Translation.values.controlRegular, controls.spacing)
                visible: space.height > 0
                Layout.preferredWidth: space.width
                Layout.preferredHeight: space.height
            }
            PillSwitch {
                id: enabledSwitchControl
                objectName: line.base + "enabled-" + line.index
                Layout.preferredWidth: Translation.measureSwitchWidth
                Layout.preferredHeight: Translation.measureSwitchHeight
                // One name per rule, so a screen reader tells the switches apart.
                readonly property string enabledLabel: line.enabledSwitch && line.enabledSwitch.accessibleName ? line.enabledSwitch.accessibleName : Ui.text(line.enabledSwitch)
                Accessible.name: enabledLabel
                readonly property string accessibleLabel: Accessible.name
                QQC2.ToolTip.text: enabledLabel
                QQC2.ToolTip.visible: hovered
                onCheckedChanged: {
                    if (line.enabledSwitch && checked !== (line.enabledSwitch.checked === true))
                        line.controller.toggle(line.enabledSwitch.id, checked);
                    checked = Qt.binding(() => line.enabledSwitch && line.enabledSwitch.checked === true);
                }
                Binding on checked {
                    value: line.enabledSwitch ? line.enabledSwitch.checked === true : false
                    restoreMode: Binding.RestoreNone
                }
            }
            QQC2.ToolButton {
                objectName: line.base + "edit-" + line.index
                readonly property string nodeId: line.editButton ? line.editButton.id : ""
                // A rule written by hand is not the editor's to rewrite: the tree has no button for it.
                visible: line.editButton !== null
                Layout.preferredWidth: Translation.values.controlRegular
                Layout.preferredHeight: Translation.values.measureControlHeight
                readonly property string editLabel: Ui.text(line.editButton)
                readonly property string readerName: line.editButton && line.editButton.accessibleName ? line.editButton.accessibleName : editLabel
                icon.source: Ui.symbolSource(line.editButton?.symbolArt, Ui.dark, Screen.devicePixelRatio)
                icon.color: "transparent"
                icon.width: Translation.iconSmall
                icon.height: Translation.iconSmall
                display: QQC2.AbstractButton.IconOnly
                text: editLabel
                Accessible.name: readerName
                QQC2.ToolTip.text: readerName
                QQC2.ToolTip.visible: hovered
                onClicked: {
                    line.controller.press(line.editButton.id);
                    line.editAsked();
                }
            }
            QQC2.ToolButton {
                objectName: line.base + "remove-" + line.index
                Layout.preferredWidth: Translation.values.controlRegular
                Layout.preferredHeight: Translation.values.measureControlHeight
                readonly property string removeLabel: Ui.text(line.removeButton) || Ui.tr("ui-rules-remove")
                // What a screen reader speaks: the sentence naming the rule, else the text.
                readonly property string readerName: line.removeButton && line.removeButton.accessibleName ? line.removeButton.accessibleName : removeLabel
                readonly property string accessibleLabel: Accessible.name
                readonly property color inkColor: Ui.mutedText
                icon.source: Ui.symbolSource(line.removeButton?.symbolArt, Ui.dark, Screen.devicePixelRatio)
                icon.color: "transparent"
                icon.width: Translation.iconSmall
                icon.height: Translation.iconSmall
                display: QQC2.AbstractButton.IconOnly
                text: removeLabel
                Accessible.name: readerName
                QQC2.ToolTip.text: readerName
                QQC2.ToolTip.visible: hovered
                onClicked: line.controller.press(line.removeButton.id)
            }
        }
    }
}
