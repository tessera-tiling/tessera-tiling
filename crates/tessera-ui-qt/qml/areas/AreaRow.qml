// SPDX-License-Identifier: GPL-3.0-or-later
// AreaRow.qml
// One window of the list: the grip that carries it to a card of the board, its check box, its
// name, the state it is in and the "Move to" and the rule button beside it. The node of the
// row, the compact form of the window and the controller that carries what the reader did back
// are the ones the page hands over; the press goes back to the page.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Rectangle {
    readonly property string nodeId: modelData.id
    readonly property bool placesItself: true
    id: line

    required property var modelData
    required property int index
    // The compact form of the window and the controller that carries what the reader did back.
    required property bool compact
    required property var controller
    // The scheme the window is in: the tint of the application's tile.
    required property var scheme
    // The values `tessera-ui` draws the page with (`.win-row`: its least height).
    required property var drawn

    // The row's button was pressed.
    signal rowPressed(string id)
    // The drag of the row began.
    signal dragStarted(string id)
    // The drag of the row is over.
    signal dragEnded()

    readonly property var select: part(modelData, "select")
    readonly property var iconNode: part(modelData, "icon")
    readonly property var appName: part(modelData, "app")
    readonly property var appTitle: part(modelData, "title")
    readonly property var mode: part(modelData, "mode")
    // The tags after the mode (`.win-tags`): the main pane, pinned, scratchpad and zoomed marks the window has.
    readonly property var marks: modelData.marksStart === null ? [] : (part(modelData, "says")?.children.slice(modelData.marksStart) ?? [])
    readonly property var move: part(modelData, "move")
    readonly property var rule: part(modelData, "rule")
    objectName: "areas-row-bg-" + modelData.key
    Layout.fillWidth: true
    implicitHeight: Math.max(row.implicitHeight + Translation.spacingComfortable, line.drawn.windowRow.minHeight)
    // The chosen windows take the selection colour over the whole line.
    color: select && select.checked ? Ui.selectionColor : "transparent"

    // The node under `node` the tree calls `name` (the row holds its parts in two groups),
    // `null` when it has none.
    function part(node, name) {
        if (!node)
            return null;
        for (const child of node.children) {
            const found = child.name === name ? child : part(child, name);
            if (found)
                return found;
        }
        return null;
    }


    // The rule between neighbours (`.win-row { border-top }`).
    Kirigami.Separator {
        visible: line.index > 0
        width: parent.width
    }

    GridLayout {
        id: row
        objectName: "areas-row-" + line.modelData.key
        anchors.fill: parent
        anchors.margins: Translation.values.spacingTight
        // In the compact window the window takes the whole line, with
        // "Move to" and the rule button under it, so the label is never cut.
        readonly property bool stacked: line.compact && line.modelData.stack
        columns: stacked ? 2 : 3
        // The pill, the choice and the rule button keep a gap wide enough that the text column
        // never runs under them.
        columnSpacing: ShellActions.windowRowGap(Ui.space(line.modelData.gap), Translation.values.spacingRelated)
        rowSpacing: columnSpacing
        RowLayout {
            Layout.fillWidth: true
            Layout.columnSpan: row.stacked ? 2 : 1
            spacing: Translation.values.spacingRelated
            // The grip carries the row to a card of the board: the drag in
            // progress is held here, the drop is the card's.
            Item {
                implicitWidth: Translation.iconSmall
                implicitHeight: Translation.iconSmall
                visible: line.move !== null
                Kirigami.Icon {
                    id: grip
                    objectName: "areas-grip-" + line.modelData.key
                    source: "handle-sort-symbolic"
                    isMask: true
                    color: Ui.textColor
                    opacity: Ui.mutedText.a
                    width: parent.width
                    height: parent.height
                    Accessible.ignored: true
                    // The drag is driven here, not bound: the move happens only on `Drag.drop()`.
                    Drag.source: line
                    Drag.hotSpot.x: width / 2
                    Drag.hotSpot.y: height / 2
                    DragHandler {
                        id: grab
                        onActiveChanged: {
                            if (active) {
                                line.dragStarted(line.modelData.id);
                                grip.Drag.active = true;
                            } else {
                                // Setting `Drag.active` false only sends drag-leave: the
                                // drop on the card under the grip is made here, while
                                // `dragRow` still names the row.
                                grip.Drag.drop();
                                grip.Drag.active = false;
                                // After the drop the card took, the grip goes home.
                                Qt.callLater(() => {
                                    if (line) {
                                        line.dragEnded();
                                    }
                                    if (grip) {
                                        grip.x = 0;
                                        grip.y = 0;
                                    }
                                });
                            }
                        }
                    }
                }
            }
            QQC2.CheckBox {
                id: pick
                readonly property color mark: Ui.accentMark(Ui.surfaceBackground)
                padding: 0
                spacing: Translation.spacingNone
                contentItem: null
                implicitWidth: indicator.implicitWidth
                implicitHeight: indicator.implicitHeight
                // Drawn by hand: the style's border all but vanishes on the dark card.
                indicator: Rectangle {
                    implicitWidth: Translation.iconSmall
                    implicitHeight: Translation.iconSmall
                    radius: ShellActions.checkboxRadius(Translation.measureControlRadius)
                    color: pick.checked ? (Ui.freeAccent ? pick.palette.highlight : Translation.colorAccent) : "transparent"
                    border.width: Translation.values.measureCardBorder
                    border.color: pick.checked ? color : Ui.mutedText
                    Rectangle {
                        objectName: pick.objectName + "-focus"
                        visible: pick.visualFocus
                        anchors.fill: parent
                        anchors.margins: -Translation.measureControlBorder - Translation.spacingHairline
                        radius: parent.radius - anchors.margins
                        color: "transparent"
                        border.width: Translation.measureControlBorder
                        border.color: pick.mark
                    }
                    Kirigami.Icon {
                        objectName: pick.objectName + "-check"
                        anchors.centerIn: parent
                        width: ShellActions.checkboxMarkSize(parent.width)
                        height: width
                        source: "checkmark-symbolic"
                        isMask: true
                        color: Ui.freeAccent ? pick.palette.highlightedText : Translation.colorOnAccent
                        visible: pick.checked
                        Accessible.ignored: true
                    }
                }
                objectName: "areas-window-" + line.modelData.key
                Accessible.name: line.modelData.accessibleName || Ui.text(line.modelData)
                checked: line.select ? line.select.checked : false
                onToggled: line.controller.toggle(line.select.id, checked)
            }
            // The tile of the application (`.app-ic`): the brand's soft fill under the icon.
            Rectangle {
                objectName: "areas-window-tile-" + line.modelData.key
                visible: line.iconNode !== null
                Layout.preferredWidth: Translation.values.measureAppTileSize
                Layout.preferredHeight: Translation.values.measureAppTileSize
                radius: Translation.measureControlRadius
                color: line.scheme ? line.scheme.window.fill : "transparent"
                Kirigami.Icon {
                    objectName: "areas-window-icon-" + line.modelData.key
                    anchors.centerIn: parent
                    width: Translation.iconSmall
                    height: Translation.iconSmall
                    source: line.iconNode ? Ui.symbol(line.iconNode.symbol) : ""
                    isMask: true
                    color: line.scheme ? line.scheme.accent.fill : Ui.textColor
                    Accessible.ignored: true
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                // The text gives way first: the pill and the choice keep their width.
                Layout.minimumWidth: 0
                spacing: Translation.values.spacingTight
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "areas-window-app-" + line.modelData.key
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    elide: Text.ElideRight
                    wrapMode: Text.NoWrap
                    font.pointSize: Translation.fontPointSizeBody
                    font.weight: Font.DemiBold
                    text: line.appName ? Ui.text(line.appName) : Ui.text(line.modelData)
                    Accessible.ignored: true
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "areas-window-title-" + line.modelData.key
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    visible: line.appTitle !== null && line.appTitle.text !== ""
                    // `.sub` wraps: a title longer than the line takes a second one and is not cut.
                    wrapMode: Text.Wrap
                    font: Kirigami.Theme.smallFont
                    color: Ui.mutedText
                    text: Ui.text(line.appTitle)
                    Accessible.ignored: true
                }
            }
            // Organized and floating windows read the same: the tree names the state.
            Pill {
                objectName: "areas-state-" + line.modelData.key
                tone: line.mode && line.mode.brand && line.scheme ? Ui.tagInk : Ui.mutedText
                maximumRadius: line.drawn.tagRadius
                text: Ui.text(line.mode)
            }
            Repeater {
                model: line.marks
                Pill {
                    required property var modelData
                    objectName: "areas-mark-" + modelData.name + "-" + line.modelData.key
                    tone: modelData.brand && line.scheme ? Ui.tagInk : Ui.mutedText
                    maximumRadius: line.drawn.tagRadius
                    text: Ui.text(modelData)
                }
            }
        }
        ChoiceBox {
            id: moveBox
            objectName: "areas-move-" + line.modelData.key
            background: Rectangle {
                // `.win-row` select takes its content's width, which leaves the
                // application's name its room in the longest locale.
                implicitWidth: Translation.values.measureEntryMinWidth
                implicitHeight: Translation.values.measureControlHeight
                radius: Translation.measureControlRadius
                color: Ui.surfaceBackground
                border.width: Translation.values.measureCardBorder
                border.color: moveBox.activeFocus || moveBox.pressed ? Kirigami.Theme.highlightColor : Ui.borderColor
            }
            Layout.fillWidth: line.compact
            Layout.minimumWidth: 0
            // Under window's check box in compact line.
            Layout.leftMargin: line.compact ? Translation.measureCompactIndent : 0
            font.pointSize: Translation.fontPointSizeBody
            visible: line.move !== null
            displayText: Ui.text(line.move)
            Accessible.name: line.move ? (line.move.accessibleName || displayText) : ""
            model: line.move ? line.move.options.map(option => option.text) : []
            onActivated: index => line.controller.choose(line.move.id, index)
        }
        QQC2.ToolButton {
            objectName: "areas-rule-" + line.modelData.key
            implicitWidth: Translation.values.controlRegular
            implicitHeight: Translation.values.measureControlHeight
            readonly property string ruleLabel: line.rule ? (line.rule.accessibleName || Ui.text(line.rule)) : ""
            // `sliders` glyph (the rules section's own, bundled), drawn in the ink of the page: the style's own
            // tool-button icon takes the theme ink, which the white row leaves unreadable.
            icon.name: "app.tesseratiling.Tessera-rules-symbolic"
            display: QQC2.AbstractButton.IconOnly
            contentItem: Kirigami.Icon {
                source: parent.icon.name
                isMask: true
                color: Ui.textColor
                implicitWidth: Translation.iconRegular
                implicitHeight: Translation.iconRegular
            }
            Accessible.name: ruleLabel
            QQC2.ToolTip.text: ruleLabel
            QQC2.ToolTip.visible: hovered
            onClicked: line.rowPressed(line.rule.id)
        }
    }
}
