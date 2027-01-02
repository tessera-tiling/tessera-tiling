// SPDX-License-Identifier: GPL-3.0-or-later
// AreasPanel.qml
// The "Areas and windows" page: the tree `tessera_ui` declares for it, drawn. A board with one
// card per area (or per monitor, on a system that cannot move windows between areas), the
// filter, the windows of the chosen card with a "Move to" on each row, a selection bar for
// several windows, and the follow switches of the Session section. Every decision is
// `AreasController`'s: this file draws the nodes it is given and tells the controller what the
// reader did to one. The drag of a row onto a card is this page's own state; the drop is the
// choice the row's node offers. The card of the board and the row of the list are components of
// their own.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.ScrollView {
    id: root
    objectName: "areas-page"

    property var model: ({ tree: null, drawn: null, notice: null })

    // The compact window has no room for the wide form of the page: its lines stack.
    readonly property bool compact: Ui.compact
    // The window the page floats its notices through, read from the root: an attached property
    // belongs to the scope object, and a handler's scope object is not an item.
    readonly property var host: QQC2.ApplicationWindow.window

    // The row the reader is dragging, "" while none is: a drag in progress is the page's own.
    property string dragRow: ""

    readonly property var page: model.tree
    readonly property string nodeId: page ? page.id.substring(0, page.id.lastIndexOf("/")) : ""
    readonly property var drawn: model.drawn
    readonly property bool dark: ShellActions.panelDark(!!(host && host.dark), Kirigami.Theme.backgroundColor.hslLightness)
    readonly property var scheme: drawn ? (dark ? drawn.dark : drawn.light) : null
    readonly property var monitorCard: part(page, "monitors")
    readonly property var monitors: part(monitorCard, "monitor-scope")
    readonly property var monitorScopeHead: part(monitorCard, "scope-head")
    readonly property var monitorScopeLabel: part(monitorScopeHead, "label")
    readonly property var monitorScopeResolution: part(monitorScopeHead, "resolution")
    readonly property var monitorTopology: monitors ? monitors.monitorTopology : null
    readonly property var board: part(page, "board")
    readonly property var head: part(page, "head")
    readonly property var searchNode: part(head, "search")
    readonly property var unavailable: part(page, "unavailable")
    readonly property var windows: part(page, "windows")
    readonly property var selection: part(page, "selection")

    Layout.fillWidth: true
    Layout.fillHeight: true
    contentWidth: availableWidth

    // Escape goes to the page; one it does not take closes the window.
    Keys.onEscapePressed: if (areas.closeAfterEscape(areas.escape())) root.host.close()

    // The child of `node` the tree calls `name`, `null` when it has none.
    function part(node, name) {
        return node ? (node.children.find(child => child.name === name) ?? null) : null;
    }

    // Every child of `node` the tree calls `name`, in tree order.
    function parts(node, name) {
        return node ? node.children.filter(child => child.name === name) : [];
    }

    function reload() {
        areas.load();
    }

    // A button, a chip, a card or a tab was pressed.
    function press(id) {
        areas.press(id);
    }

    // The reader chose option `index` of the pop-up `id`.
    function choose(id, index) {
        areas.choose(id, index);
    }

    // The row `row` (a node id) was dropped on the card `key`.
    function dropRow(row, key) {
        if (row !== "") {
            areas.dropRow(row, String(key));
        }
    }

    QuestionPrompt {
        id: consentPrompt
        objectName: "areas-consent"
        actionPrefix: "areas-consent"
        question: root.model.dialog ?? null
        onAnswered: name => {
            const node = Ui.part(question, name)
            if (node)
                root.press(node.id)
        }
    }

    AreasController {
        id: areas
        objectName: "areas-controller"
        onDataChanged: {
            const next = JSON.parse(data);
            // A page notice floats once, when the core gives it another identity; one the core
            // expired leaves the window with it.
            const shown = root.model.notice;
            const notice = next.notice;
            const noticeChange = ShellActions.pageToastChange(shown !== null, String(shown?.id ?? ""), shown?.text ?? "",
                notice !== null, String(notice?.id ?? ""), notice?.text ?? "");
            Ui.redraw(column, () => { root.model = next; });
            if (next.dialog && !consentPrompt.opened)
                consentPrompt.open();
            else if (!next.dialog && consentPrompt.opened)
                consentPrompt.close();
            const window = root.host;
            if (noticeChange === 1 && window && window.say) {
                const undoId = next.notice.undoId;
                window.say(next.notice, undoId === "" ? null : () => root.press(undoId), "areas-undo", next.notice.id);
            } else if (noticeChange === 2 && window && window.closePageToast) {
                window.closePageToast();
            }
        }
    }

    Component.onCompleted: {
        root.contentItem.objectName = "areas-view";
        Ui.host = QQC2.ApplicationWindow.window ?? Ui.host;
        Bus.attach();
        reload();
    }

    Connections {
        target: Bus
        function onRefresh() { root.reload(); }
        function onRendered() { areas.render(); }
    }


    ColumnLayout {
        id: column
        width: root.availableWidth
        readonly property string nodeId: root.page ? root.page.id : ""
        spacing: Ui.space(root.page ? root.page.gap : null)

        Kirigami.InlineMessage {
            readonly property var band: root.part(root.page, "integration")
            readonly property var button: band && band.children.length > 1 ? band.children[1] : null
            Layout.fillWidth: true
            visible: !!band
            text: band ? band.children[0].children.map(line => line.text).join("\n") : ""
            actions: [
                Kirigami.Action {
                    objectName: "areas-integration"
                    enabled: !!parentBand.button && parentBand.button.enabled
                    visible: !!parentBand.button
                    text: parentBand.button ? parentBand.button.text : ""
                    onTriggered: root.press(parentBand.button.id)
                }
            ]
            id: parentBand
        }

        // The map of monitors (`.mon-scope`): the nodes centred, each sized from its screen, and
        // under them the band that names the scope. The selector is the only monitor control; its
        // nodes report the selected monitor to the controller.
        Rectangle {
            readonly property string nodeId: root.monitorCard?.id ?? ""
            readonly property bool placesItself: true
            id: monitorCardBox
            objectName: "areas-monitor-selector"
            readonly property color brand: root.scheme ? root.scheme.accent.fill : Ui.accentColor
            Layout.fillWidth: true
            Layout.topMargin: Ui.lead(root.monitorCard, root.page ? root.page.gap : null)
            visible: root.monitorTopology !== null
            implicitHeight: monitorColumn.implicitHeight
            radius: Translation.values.measureCardRadius
            color: Ui.surfaceBackground
            clip: true

            ColumnLayout {
                id: monitorColumn
                width: parent.width
                spacing: Translation.spacingNone

                Item {
                    id: topology
                    objectName: "areas-monitor-map"
                    Layout.fillWidth: true
                    Layout.preferredHeight: nodes.implicitHeight + 2 * Translation.values.spacingRelated

                    // shortcut: a wrapped second line is left-aligned, not centred; upgrade when
                    // a session reports more monitors than fit one line.
                    Flow {
                        id: nodes
                        objectName: "areas-monitor-nodes"
                        readonly property var list: root.monitorTopology ? root.monitorTopology.monitors : []
                        readonly property real rowWidth: list.reduce((sum, mon) => sum + mon.nodeWidth, 0) + Math.max(0, list.length - 1) * spacing
                        width: Math.min(topology.width - 2 * Translation.values.spacingRelated, rowWidth)
                        x: (topology.width - width) / 2
                        y: Translation.values.spacingRelated
                        spacing: Translation.measureMonitorGap

                        Repeater {
                            model: nodes.list

                            delegate: QQC2.Button {
                                id: monitor
                                required property var modelData
                                readonly property var controlNode: root.monitors.children.find(child => child.key === String(modelData.id)) ?? null
                                objectName: "areas-monitor-node-" + modelData.id
                                width: modelData.nodeWidth
                                height: modelData.nodeHeight
                                leftPadding: Translation.measureMonitorNodePadH
                                rightPadding: Translation.measureMonitorNodePadH
                                topPadding: Translation.measureMonitorNodePadV
                                bottomPadding: Translation.measureMonitorNodePadV
                                text: modelData.name
                                checkable: true
                                checked: controlNode ? controlNode.checked === true : modelData.active
                                Accessible.name: text
                                Accessible.checked: checked
                                onClicked: {
                                    checked = Qt.binding(() => controlNode ? controlNode.checked === true : modelData.active);
                                    if (controlNode)
                                        root.press(controlNode.id);
                                }

                                contentItem: Item {
                                    ColumnLayout {
                                        anchors.centerIn: parent
                                        width: parent.width
                                        spacing: Translation.measureMonitorNodeLineGap
                                        QQC2.Label {
                                            textFormat: Text.PlainText
                                            objectName: monitor.objectName + "-name"
                                            Layout.fillWidth: true
                                            text: monitor.text
                                            font.pointSize: Translation.fontPointSizeBody * Translation.scaleMonitorName
                                            font.weight: Translation.values.weightMonitorName
                                            color: Ui.textColor
                                            horizontalAlignment: Text.AlignHCenter
                                            elide: Text.ElideRight
                                        }
                                        QQC2.Label {
                                            textFormat: Text.PlainText
                                            objectName: monitor.objectName + "-connector"
                                            Layout.fillWidth: true
                                            visible: !!monitor.modelData.connector
                                            text: monitor.modelData.connector ?? ""
                                            font.pointSize: Translation.fontPointSizeBody * Translation.scaleMonitorConnector
                                            color: Ui.mutedText
                                            horizontalAlignment: Text.AlignHCenter
                                            elide: Text.ElideRight
                                        }
                                    }
                                }
                                background: Rectangle {
                                    radius: Translation.measureControlRadius
                                    color: monitor.checked
                                        ? Qt.tint(Ui.surfaceBackground, Qt.alpha(monitorCardBox.brand, Translation.opacityMonitorActive))
                                        : Qt.alpha(Ui.borderColor, Ui.borderColor.a * Translation.opacityMonitorNode)
                                    border.width: Translation.measureMonitorBorder
                                    border.color: monitor.checked ? monitorCardBox.brand : Ui.borderColor
                                }
                            }
                        }
                    }
                }

                // The band under the map (`.mon-scope-head`): a rule above, the scope on the left
                // with the monitor's name in bold, its resolution in a tag on the right.
                Rectangle {
                    id: scopeBand
                    objectName: "areas-monitor-band"
                    Layout.fillWidth: true
                    visible: root.monitorTopology && root.monitorTopology.scope !== null
                    implicitHeight: scopeRow.implicitHeight + 2 * Translation.measureMonitorHeadPadV
                    color: Qt.alpha(Ui.borderColor, Ui.borderColor.a * Translation.opacityMonitorHead)

                    Rectangle {
                        width: parent.width
                        height: Translation.values.measureHairline
                        color: Ui.borderColor
                    }

                    RowLayout {
                        id: scopeRow
                        x: Translation.measureMonitorHeadPadH
                        y: Translation.measureMonitorHeadPadV
                        width: parent.width - 2 * Translation.measureMonitorHeadPadH
                        spacing: Translation.values.spacingTight

                        // The whole sentence is `text`; the monitor's name inside it is drawn bold.
                        Flow {
                            id: scopeText
                            objectName: "areas-monitor-scope"
                            readonly property string text: root.monitorScopeLabel ? root.monitorScopeLabel.text : ""
                            readonly property string monitorName: root.monitorTopology && root.monitorTopology.scope ? root.monitorTopology.scope.monitor : ""
                            readonly property int at: monitorName === "" ? -1 : text.lastIndexOf(monitorName)
                            Layout.fillWidth: true
                            Accessible.name: text
                            Accessible.role: Accessible.StaticText
                            QQC2.Label {
                                textFormat: Text.PlainText
                                width: Math.min(implicitWidth, scopeText.width)
                                wrapMode: Text.Wrap
                                text: scopeText.at < 0 ? scopeText.text : scopeText.text.slice(0, scopeText.at)
                                font.pointSize: Translation.fontPointSizeBody * Translation.scaleMonitorHead
                            }
                            QQC2.Label {
                                textFormat: Text.PlainText
                                width: Math.min(implicitWidth, scopeText.width)
                                wrapMode: Text.Wrap
                                visible: scopeText.at >= 0
                                text: scopeText.monitorName
                                font.pointSize: Translation.fontPointSizeBody * Translation.scaleMonitorHead
                                font.weight: Translation.values.weightMonitorScope
                            }
                            QQC2.Label {
                                textFormat: Text.PlainText
                                width: Math.min(implicitWidth, scopeText.width)
                                wrapMode: Text.Wrap
                                visible: scopeText.at >= 0
                                text: scopeText.at < 0 ? "" : scopeText.text.slice(scopeText.at + scopeText.monitorName.length)
                                font.pointSize: Translation.fontPointSizeBody * Translation.scaleMonitorHead
                            }
                        }

                        Pill {
                            objectName: "areas-monitor-resolution"
                            tone: Ui.mutedText
                            maximumRadius: root.drawn?.tagRadius ?? Translation.measureControlRadius
                            text: root.monitorScopeResolution ? root.monitorScopeResolution.text : ""
                        }
                    }
                }
            }

            // The card's outline over its band, so the band's fill stops at the border.
            Rectangle {
                anchors.fill: parent
                radius: monitorCardBox.radius
                color: "transparent"
                border.width: Translation.values.measureCardBorder
                border.color: Ui.borderColor
            }
        }
        GridLayout {
            readonly property string nodeId: root.board?.id ?? ""
            objectName: "areas-board"
            Layout.fillWidth: true
            Layout.topMargin: Ui.lead(root.board, root.page ? root.page.gap : null)
            columnSpacing: Translation.measureAreaBoardGap
            rowSpacing: columnSpacing
            // The core counts the columns for the window's width and the cards it holds.
            columns: ShellActions.boardColumns(Math.round(root.host ? root.host.width : root.width), root.board ? root.board.children.length : 0)
            Repeater {
                model: root.board ? root.board.children : []
                AreaCard {
                    drawn: root.drawn
                    scheme: root.scheme
                    controller: areas
                    dragRow: root.dragRow
                    onCardPressed: id => root.press(id)
                    onDropped: (row, key) => { root.dragRow = ""; root.dropRow(row, key); }
                }
            }
        }

        // The title of the list with the search beside it; the compact window stacks them.
        GridLayout {
            readonly property string nodeId: root.head?.id ?? ""
            objectName: "areas-list-head"
            Layout.fillWidth: true
            Layout.topMargin: Ui.lead(root.head, root.page ? root.page.gap : null)
            columns: root.compact && root.head && root.head.stack ? 1 : 2
            QQC2.Label {
                textFormat: Text.PlainText
                readonly property string nodeId: root.part(root.head, "title")?.id ?? ""
                objectName: "areas-heading"
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignVCenter
                font.pointSize: Translation.fontPointSizeBody
                font.weight: Ui.weight(root.part(root.head, "title"))
                visible: root.head !== null
                text: root.part(root.head, "title") ? root.part(root.head, "title").text : ""
                wrapMode: Text.Wrap
            }
            QQC2.TextField {
                readonly property string nodeId: root.part(root.head, "search")?.id ?? ""
                id: search
                objectName: "areas-search"
                Layout.fillWidth: root.compact
                // The minimum width the core declares, or what the placeholder needs in a longer language.
                implicitWidth: Math.max(root.drawn && root.drawn.areas ? root.drawn.areas.filterWidth : Ui.measure(root.searchNode ? root.searchNode.size : null), placeholderSize.width + leftPadding + rightPadding + Translation.values.spacingTight)
                placeholderText: root.searchNode ? root.searchNode.text : ""
                Accessible.name: root.searchNode ? (root.searchNode.accessibleName || placeholderText) : ""
                // The field: a white box with a hairline, never the flat
                // grey of the style's field. Its own background carries no size, so the box
                // keeps the control height the page draws every entry with.
                implicitHeight: Translation.values.measureControlHeight
                leftPadding: Translation.values.spacingControlPadH
                rightPadding: Translation.values.spacingControlPadH
                background: Rectangle {
                    radius: Translation.measureControlRadius
                    color: Kirigami.Theme.backgroundColor
                    border.width: search.activeFocus ? Translation.spacingHairline : Translation.values.measureCardBorder
                    border.color: search.activeFocus ? Kirigami.Theme.highlightColor : Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutlineMid)
                }
                // The text in edit is this field's; the page learns it as the reader types and
                // shows its own text again when an Escape drops it.
                onTextChanged: if (root.searchNode && text !== (root.searchNode.value || "")) areas.edit(root.searchNode.id, text)
                Binding on text {
                    value: root.searchNode && root.searchNode.value ? root.searchNode.value : ""
                    restoreMode: Binding.RestoreNone
                }
                // Escape goes to the page; one it does not take closes the window.
                Keys.onEscapePressed: if (areas.closeAfterEscape(areas.escape())) root.host.close()
                TextMetrics {
                    id: placeholderSize
                    font: search.font
                    text: search.placeholderText
                }
            }
        }

        QQC2.Label {
            textFormat: Text.PlainText
            readonly property string nodeId: root.unavailable?.id ?? ""
            objectName: "areas-unavailable"
            Layout.fillWidth: true
            Layout.topMargin: Ui.lead(root.unavailable, root.page ? root.page.gap : null)
            visible: root.unavailable !== null
            text: root.unavailable ? root.unavailable.text : ""
            wrapMode: Text.Wrap
        }

        CardFrame {
            readonly property string nodeId: root.windows?.id ?? ""
            objectName: "areas-list"
            Layout.fillWidth: true
            Layout.topMargin: Ui.lead(root.windows, root.page ? root.page.gap : null)
            visible: root.windows !== null
            padding: Translation.spacingHairline
            background: Rectangle {
                radius: Translation.values.measureCardRadius
                color: Ui.surfaceBackground
                border.width: Translation.values.measureCardBorder
                border.color: Ui.borderColor
            }
            contentItem: ColumnLayout {
                spacing: Translation.spacingNone
                Repeater {
                    model: root.parts(root.windows, "row")
                    // The chosen windows take the selection colour over the whole line.
                    AreaRow {
                        drawn: root.drawn
                        compact: root.compact
                        scheme: root.scheme
                        controller: areas
                        onRowPressed: id => root.press(id)
                        onDragStarted: id => root.dragRow = id
                        onDragEnded: root.dragRow = ""
                    }
                }
                // An empty list says so, centred, with what to do.
                ColumnLayout {
                    readonly property string nodeId: node?.id ?? ""
                    id: empty
                    readonly property var node: root.part(root.windows, "empty")
                    objectName: "areas-empty"
                    Layout.fillWidth: true
                    Layout.margins: Translation.values.spacingSection
                    visible: node !== null
                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: root.part(empty.node, "title")?.id ?? ""
                        objectName: "areas-empty-text"
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.Wrap
                        font.weight: Ui.weight(root.part(empty.node, "title"))
                        text: root.part(empty.node, "title") ? root.part(empty.node, "title").text : ""
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: root.part(empty.node, "hint")?.id ?? ""
                        objectName: "areas-empty-hint"
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.Wrap
                        color: Ui.mutedText
                        text: root.part(empty.node, "hint") ? root.part(empty.node, "hint").text : ""
                    }
                }
            }
        }

        // The bar sits where the list ends and sticks to the foot of the viewport when that is
        // below the fold (`.bulk { position: sticky; bottom: 14px }`): the slot keeps its room in
        // the column, the bar itself is a child of the scroll view and follows the scroll.
        // The slot stands for the node: the core places it with the page, and the bar floats.
        Item {
            readonly property string nodeId: root.selection?.id ?? ""
            readonly property bool placesItself: true
            id: barSlot
            objectName: "areas-selection-slot"
            Layout.fillWidth: true
            implicitHeight: bar.implicitHeight
            visible: root.selection !== null
        }
        QQC2.Frame {
            id: bar
            objectName: "areas-selection-bar"
            readonly property var move: root.part(root.selection, "move")
            parent: root
            z: 4
            x: column.x + barSlot.x
            // How far the bar floats above the foot of the page: the gutter the core names.
            readonly property real footGap: Translation.values.spacingFloat
            y: Math.min(column.y + barSlot.y - root.contentItem.contentY, root.height - height - footGap)
            width: barSlot.width
            visible: root.selection !== null
            background: Rectangle {
                radius: Translation.values.measureCardRadius
                color: Kirigami.Theme.backgroundColor
                border.width: Translation.measureControlBorder
                border.color: Ui.accentColor
            }
            // The compact window stacks the count and the buttons.
            contentItem: GridLayout {
                columns: root.compact && root.selection && root.selection.stack ? 1 : 3
                columnSpacing: Ui.space(root.selection ? root.selection.gap : null)
                rowSpacing: columnSpacing
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "areas-selection"
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    font.weight: Ui.weight(root.part(root.selection, "count"))
                    text: root.part(root.selection, "count") ? root.part(root.selection, "count").text : ""
                }
                ChoiceBox {
                    objectName: "areas-bar-move"
                    visible: bar.move !== null
                    displayText: bar.move ? bar.move.text : ""
                    Accessible.name: bar.move ? (bar.move.accessibleName || displayText) : ""
                    // Nobody chose the option the keys start at.
                    Accessible.description: ""
                    model: bar.move ? bar.move.options.map(option => option.text) : []
                    // The arrow keys of the closed box start at the first option.
                    selected: areas.closedMoveIndex()
                    onActivated: index => root.choose(bar.move.id, index)
                }
                QQC2.Button {
                    objectName: "areas-clear"
                    readonly property var clear: root.part(root.selection, "clear")
                    flat: true
                    text: clear ? clear.text : ""
                    onClicked: root.press(clear.id)
                }
            }
        }

        // "When moving" and "Monitors": each title with its rule, then the switches the tree declares in a Plasma form list.
        Repeater {
            model: JSON.parse(SettingsPolicy.areasTail())
            ColumnLayout {
                readonly property string nodeId: group?.id ?? ""
                id: onMove
                objectName: "areas-" + modelData
                required property string modelData
                readonly property var group: root.part(root.page, modelData)
                Layout.fillWidth: true
                Layout.topMargin: Ui.lead(onMove.group, root.page ? root.page.gap : null)
                spacing: Translation.spacingNone
                visible: group !== null
                GroupHeading {
                    objectName: "areas-" + onMove.modelData + "-heading"
                    Layout.fillWidth: true
                    title: Ui.text(onMove.group)
                }
                FormListCard {
                    readonly property string nodeId: root.part(onMove.group, "card")?.id ?? ""
                    Layout.fillWidth: true
                    Repeater {
                        model: root.parts(root.part(onMove.group, "card"), "row")
                        SwitchRow {
                            readonly property string nodeId: modelData.id
                            controlNodeId: control?.id ?? ""
                            descriptionNodeId: root.part(modelData, "description")?.id ?? ""
                            required property var modelData
                            readonly property var control: root.part(modelData, "control")
                            objectName: "areas-follow-" + modelData.key
                            Layout.fillWidth: true
                            // Plasma form row (`.row`): the label aligned right with its
                            // colon, the switch, the help beside it; no card behind.
                            formRow: true
                            sideHelp: true
                            // The form-card band the delegate paints is not this row's card.
                            background: Rectangle { color: "transparent" }
                            label: Ui.text(modelData)
                            description: Ui.text(root.part(modelData, "description"))
                            enabled: control.enabled
                            Accessible.name: label
                            checked: control.checked === true
                            onToggled: {
                                const wanted = checked;
                                checked = Qt.binding(() => control.checked === true);
                                areas.toggle(control.id, wanted);
                            }
                        }
                    }
                }
            }
        }
    }
}
