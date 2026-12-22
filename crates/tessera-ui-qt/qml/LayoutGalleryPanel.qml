// SPDX-License-Identifier: GPL-3.0-or-later
// LayoutGalleryPanel.qml
// The "Layouts" page: the tree `tessera-ui` declares for it (`pages::layouts`), drawn. The
// top of the page is the cycle beside the card of the layout shown: the list holds one row per
// layout of the cycle with its number, its picture, its name and where it is in use, and the
// row that adds a layout; the card holds the picture of the layout shown, its stepper of
// sample windows, its name with the tag of where it is in use, what it does, the button that
// puts it in use, its main pane and the buttons that move it or take it out. "Where to use"
// follows, then the rows of the section the page does not draw itself. Every decision is
// `LayoutsController`'s: this file draws the nodes it is given and tells the controller what
// the reader did to one. The pictures are the layouts' own drawing, a slot the
// controller fills.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard
import app.tesseratiling.tessera

QQC2.ScrollView {
    id: root

    Layout.fillWidth: true
    Layout.fillHeight: true
    contentWidth: availableWidth

    // The tree the controller declares, the values the cards are drawn with, what the last input
    // said and where it sent the focus, and the question the page asked.
    property var model: ({ tree: null, drawn: null, heard: ({ seq: 0, text: "", focus: "" }), dialog: null })
    // The rows of the model that belong to this page (the minimum size, the start, the limits),
    // which the panel draws after its parts; null when the panel is loaded without a window.
    property var rowsModel: null

    // The compact window has no room for the wide form of the page: the columns stack.
    readonly property bool compact: Ui.compact
    // The window the page floats its notices through, read from the root.
    readonly property var host: QQC2.ApplicationWindow.window
    // Whether the window draws a dark theme: the pictures are drawn in the colors of this scheme.
    readonly property bool dark: (host && host.dark) || (Kirigami.Theme.backgroundColor.hslLightness < 0.5)

    readonly property var page: model.tree
    readonly property var drawn: model.drawn
    // The layout suggested for a monitor; it exists only until the reader answers it.
    readonly property var suggestion: Ui.parts(Ui.part(page, "page-head"), "banner").find(band => band.key === "layout-suggestion") ?? null
    // The custom layouts that fail, and why; it exists only while one does.
    readonly property var failure: Ui.part(page, "banner")
    // The top of the page: the column of the cycle beside the card of the layout shown.
    readonly property var split: Ui.part(page, "split")
    // The column of the cycle: its header and list.
    readonly property var cycle: Ui.part(split, "cycle")
    readonly property var headRow: Ui.part(cycle, "head")
    readonly property var cycleHeading: Ui.part(headRow, "heading")
    readonly property var hintNode: Ui.part(headRow, "reorder-hint")
    readonly property var gallery: Ui.part(cycle, "gallery")
    // One row per layout of the cycle, in cycle order, then the row that adds one.
    readonly property var cards: Ui.parts(gallery, "card")
    readonly property var add: Ui.part(gallery, "add")
    // The card of the layout the rows show as chosen.
    readonly property var detail: Ui.part(split, "detail")
    // Why the last cycle edit was refused; it exists only while the refusal stands.
    readonly property var galleryError: Ui.part(page, "error")
    readonly property var where: Ui.part(page, "where")
    // Behavior groups stay open and use plain group headings, not collapsible fold headers.
    readonly property var behavior: Ui.part(page, "behavior")
    readonly property var behaviorCard: Ui.part(behavior, "card")
    readonly property var customFold: Ui.part(behaviorCard, "custom")
    readonly property var folds: ({})
    readonly property var table: Ui.part(where, "table")
    readonly property var head: Ui.part(table, "head")
    // What the last input said, for the screen reader.
    property string spoken: ""

    // The sheet the state asks for ("Add to the cycle"), if any: its node as the controller
    // hands it, the grid of its cards and its notes.
    readonly property var sheetNode: model.dialog ?? null
    readonly property var catalog: Ui.part(sheetNode, "catalog")
    readonly property var sheetNotes: sheetNode ? sheetNode.children.filter(child => child.kind === "Note") : []

    // Reads the page again from the application's current snapshot.
    function reload() {
        layouts.load();
    }

    function press(id) {
        layouts.press(id);
    }

    function number(id, value) {
        layouts.number(id, value);
    }

    // The control of the page that stands for the node `id`: the one that names it in `nodeId`.
    function nodeItem(item, id) {
        if (item.nodeId === id && item.visible)
            return item;
        for (const child of item.children) {
            const found = root.nodeItem(child, id);
            if (found)
                return found;
        }
        return null;
    }

    // The control that stands for the setting `anchor`, a search answer's target.
    function anchorItem(item, anchor) {
        if (item.anchorKey === anchor)
            return item;
        for (const child of item.children) {
            const found = root.anchorItem(child, anchor);
            if (found)
                return found;
        }
        return null;
    }

    // What the last input said, for the screen reader, and where it sent the focus: the page is
    // drawn again first, so the control exists when the focus goes to it.
    function hear(heard) {
        root.spoken = heard.text;
        // Orca speaks an active announce, not the layout-moved label's name change alone (mirrors Toast.qml).
        if (root.spoken !== "")
            Accessible.announce(root.spoken, Accessible.Polite);
        if (heard.focus === "")
            return;
        Qt.callLater(() => {
            const item = root.nodeItem(body, heard.focus);
            if (item)
                item.forceActiveFocus();
        });
    }

    // Scrolls to the row that holds `anchor`, so a search answer lands on a shown control: a row
    // of the model, or a control the panel draws itself.
    function reveal(anchor) {
        layouts.reveal(anchor);
        Qt.callLater(() => {
            const row = root.rowsModel ? root.rowsModel.rowOfAnchor(anchor) : -1;
            const item = root.anchorItem(body, anchor) ?? (row >= 0 ? rowList.itemAtIndex(row) : null);
            if (!item)
                return;
            const flick = root.contentItem;
            const y = item.mapToItem(flick.contentItem, 0, 0).y;
            flick.contentY = Math.max(0, Math.min(y, flick.contentHeight - flick.height));
        });
    }

    // The picture of the layout `key`; the arguments make the binding draw it again with every
    // new tree and every change of the theme.
    function previewSource(key, tree, dark) {
        return layouts.preview(key, dark);
    }

    // The big picture of the detail pane: the same, with the gap and the screen edges the user set.
    function detailPreviewSource(key, tree, dark) {
        return layouts.detailPreview(key, dark);
    }

    // The glyph of a symbol the core names beside a node's text, as this look draws it; empty
    // for a symbol this look has no glyph for.
    function iconFor(symbol) {
        switch (symbol) {
        case "plus": return "list-add-symbolic";
        case "moveearlier": return "go-up-symbolic";
        case "movelater": return "go-down-symbolic";
        case "remove": return "user-trash-symbolic";
        default: return "";
        }
    }

    // "- N +" box over the native spin box: it keeps the value, the range and the keys.
    component Stepper: QQC2.SpinBox {
        id: step

        padding: 0
        editable: true
        implicitWidth: Translation.controlCompact * 3
        implicitHeight: Translation.controlCompact
        contentItem: TextInput {
            text: step.textFromValue(step.value, step.locale)
            font: step.font
            color: Kirigami.Theme.textColor
            horizontalAlignment: Qt.AlignHCenter
            verticalAlignment: Qt.AlignVCenter
            selectByMouse: true
            validator: step.validator
            inputMethodHints: Qt.ImhFormattedNumbersOnly
        }
        up.indicator: Item {
            x: step.width - width
            height: step.height
            implicitWidth: Translation.controlCompact
            opacity: step.enabled && step.value < step.to ? 1 : Translation.opacityHint

            QQC2.Label {
                anchors.centerIn: parent
                objectName: step.objectName + "-plus"
                text: "+"
                Accessible.ignored: true
            }
        }
        down.indicator: Item {
            height: step.height
            implicitWidth: Translation.controlCompact
            opacity: step.enabled && step.value > step.from ? 1 : Translation.opacityHint

            QQC2.Label {
                anchors.centerIn: parent
                objectName: step.objectName + "-minus"
                text: "\u2212"
                Accessible.ignored: true
            }
        }
        background: Rectangle {
            radius: Translation.measureControlRadius
            color: Ui.surfaceBackground
            border.width: Translation.measureCardBorder
            border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutline)
        }
    }

    // Slider: a thick round track filled up to a round handle.
    component RatioSlider: QQC2.Slider {
        id: bar

        // The accent in force: the theme highlight keeps the platform accent under a custom one.
        property color fill: Kirigami.Theme.highlightColor

        implicitHeight: Translation.iconSmall
        background: Rectangle {
            x: bar.leftPadding
            y: bar.topPadding + bar.availableHeight / 2 - height / 2
            width: bar.availableWidth
            height: Translation.spacingSymbol
            radius: height / 2
            color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityDescription)

            Rectangle {
                width: bar.visualPosition * parent.width
                height: parent.height
                radius: parent.radius
                color: bar.fill
            }
        }
        handle: Rectangle {
            x: bar.leftPadding + bar.visualPosition * (bar.availableWidth - width)
            y: bar.topPadding + bar.availableHeight / 2 - height / 2
            implicitWidth: Translation.iconSmall
            implicitHeight: Translation.iconSmall
            radius: width / 2
            color: Ui.surfaceBackground
            border.width: Translation.spacingHairline
            border.color: bar.fill
        }
    }

    LayoutsController {
        id: layouts

        objectName: "layouts-controller"
        onDataChanged: {
            const next = JSON.parse(data);
            const heard = next.heard.seq !== root.model.heard.seq ? next.heard : null;
            root.model = next;
            if (heard)
                root.hear(heard);
        }
    }

    Component.onCompleted: {
        Ui.host = QQC2.ApplicationWindow.window;
        Bus.attach();
        reload();
    }

    Connections {
        target: Bus

        function onRefresh() {
            root.reload();
        }
        function onRendered() { layouts.render(); }
    }

    // The sheet the state opens over the page: its title and its buttons are the node's; the
    // body holds the grid of the cards and the notes the node carries.
    OverlaySheet {
        id: sheet

        objectName: "layouts-sheet"
        node: root.sheetNode
        visible: root.sheetNode !== null
        onPressed: id => layouts.press(id)

        // One block per family the core publishes: its heading, then the grid of its cards.
        ColumnLayout {
            Layout.fillWidth: true
            spacing: Ui.space(root.catalog ? root.catalog.gap : null)

            Repeater {
                objectName: "layouts-sheet-families"
                model: root.catalog ? root.catalog.children : []

                ColumnLayout {
                    id: family

                    required property var modelData
                    required property int index
                    readonly property var heading: Ui.part(modelData, "heading")
                    readonly property var cards: Ui.part(modelData, "cards")

                    Layout.fillWidth: true
                    spacing: Ui.space(modelData.gap)

                    QQC2.Label {
                        objectName: "layouts-sheet-family-" + family.index
                        Layout.fillWidth: true
                        text: Ui.text(family.heading)
                        font.weight: Font.DemiBold
                        wrapMode: Text.Wrap
                    }

                    GridLayout {
                        Layout.fillWidth: true
                        columnSpacing: Ui.space(family.cards ? family.cards.gap : null)
                        rowSpacing: columnSpacing
                        columns: family.cards && family.cards.grid
                                 ? ShellActions.gridColumns(Math.round(width), Math.round(columnSpacing),
                                     Math.ceil(Ui.measure(family.cards.grid.min)),
                                     family.cards.grid.max, family.cards.children.length)
                                 : 1

                        Repeater {
                            objectName: "layouts-sheet-cards-" + family.index
                            model: family.cards ? family.cards.children : []

                            QQC2.ItemDelegate {
                                id: card

                                required property var modelData
                                readonly property var picture: Ui.part(modelData, "preview")
                                readonly property var label: Ui.part(modelData, "name")

                                objectName: "layouts-sheet-card-" + (picture ? picture.key : modelData.key)

                                // The narrowest the core declares for a catalog card
                                // (`SizeRule::AtLeast(GalleryCardMinWidth)`), as the table gives it.
                                Layout.fillWidth: true
                                Layout.minimumWidth: Ui.measure(modelData.size)
                                Layout.preferredWidth: 1
                                onClicked: sheet.pressed(card.modelData.id)
                                Accessible.name: card.modelData.text

                                contentItem: ColumnLayout {
                                    spacing: Translation.spacingTight

                                    Image {
                                        source: card.picture ? root.previewSource(card.picture.key, root.model, root.dark) : ""
                                        fillMode: Image.PreserveAspectFit
                                        // The vector is drawn at the size it is shown, not shrunk from a larger raster: strokes and gaps survive.
                                        sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: width * (card.picture && card.picture.preview ? card.picture.preview.aspect : 0)
                                        Accessible.ignored: true
                                    }

                                    QQC2.Label {
                                        objectName: "layouts-sheet-card-name-" + (card.picture ? card.picture.key : card.modelData.key)
                                        Layout.fillWidth: true
                                        horizontalAlignment: Text.AlignHCenter
                                        elide: Text.ElideRight
                                        text: Ui.text(card.label)
                                        font.weight: Ui.weight(card.label)
                                        Accessible.ignored: true
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // What the sheet says beside the grid: how many layouts it offers, or that none is left.
        Repeater {
            model: root.sheetNotes

            QQC2.Label {
                required property var modelData
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: Ui.text(modelData)
            }
        }
    }

    // A button of a band: the part of its node called `part`, as an item that names its node.
    component BandAction: Kirigami.Action {
        id: answer
        required property Band message
        required property string part
        readonly property var node: Ui.part(message.band, part)
        visible: node !== null
        text: Ui.text(node)
        onTriggered: root.press(node.id)
        displayComponent: QQC2.Button {
            objectName: answer.message.objectName + "-" + answer.part
            readonly property string nodeId: answer.node ? answer.node.id : ""
            action: answer
        }
    }

    // A band the core puts over the cycle: its sentence and the buttons it has.
    component Band: Kirigami.InlineMessage {
        id: bandItem
        property var band: null
        readonly property string nodeId: band ? band.id : ""
        readonly property bool failed: band !== null && band.level === "failure"
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        visible: band !== null
        type: failed ? Kirigami.MessageType.Error : Kirigami.MessageType.Information
        text: band ? (band.accessibleName ?? "") : ""
        Accessible.role: failed ? Accessible.AlertMessage : Accessible.StatusBar
        Accessible.name: text
        actions: [
            BandAction { message: bandItem; part: "action" },
            BandAction { message: bandItem; part: "dismiss" }
        ]
    }

    ColumnLayout {
        id: body

        width: root.availableWidth
        spacing: Ui.space(root.page ? root.page.gap : null)

        // What the last input said (the place a layout took, the layout added or put in use).
        QQC2.Label {
            objectName: "layout-moved"
            Layout.fillWidth: true
            visible: root.spoken !== ""
            text: root.spoken
            wrapMode: Text.Wrap
            color: Ui.mutedText
            Accessible.role: Accessible.StatusBar
            Accessible.name: text
        }

        Band {
            objectName: "layouts-suggestion"
            band: root.suggestion
        }

        Band {
            objectName: "layouts-failure"
            band: root.failure
            Layout.topMargin: root.suggestion ? Ui.lead(root.failure, root.page.gap) : 0
        }

        // The cycle: a title, the list of the cycle in one column and the card of the layout
        // shown in the other; in the compact window the card stacks under the list.
        ColumnLayout {
            objectName: "layouts-cycle"
            Layout.fillWidth: true
            // Under the band the tree names another gap than the one between the parts.
            Layout.topMargin: root.suggestion ? Ui.lead(root.split, root.page.gap) : 0
            visible: root.cycle !== null
            spacing: Ui.space(root.cycle ? root.cycle.gap : null)

            GridLayout {
                id: splitGrid
                objectName: "layouts-split"
                Layout.fillWidth: true
                readonly property bool stacked: root.compact && root.split && root.split.stack
                // The core's split stretches its children across its axis: beside each
                // other the cycle and the card take the height of the taller.
                readonly property bool stretch: root.split && root.split.align === "stretch"
                // Where the parts stand, and how wide a column may grow, is the core's to say.
                readonly property var cells: JSON.parse(ShellActions.splitCells(stacked))
                readonly property real columnMaxWidth: cells.maxWidth === null
                    ? Number.POSITIVE_INFINITY : cells.maxWidth
                columns: cells.columns
                columnSpacing: Ui.space(root.split ? root.split.gap : null)
                rowSpacing: columnSpacing

                GridLayout {
                    id: cycleHeader
                    Layout.row: splitGrid.cells.title.row
                    Layout.column: splitGrid.cells.title.column
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    Layout.preferredWidth: splitGrid.stacked ? -1 : 1
                    Layout.maximumWidth: splitGrid.columnMaxWidth
                    Layout.alignment: Qt.AlignTop
                    columns: root.compact && root.headRow && root.headRow.stack ? 1 : 2
                    columnSpacing: Ui.space(root.headRow ? root.headRow.gap : null)
                    rowSpacing: columnSpacing

                    QQC2.Label {
                        objectName: "layouts-cycle-title"
                        Layout.maximumWidth: cycleHeader.width
                        font.pointSize: Translation.fontPointSizeBody
                        font.weight: Font.DemiBold
                        wrapMode: Text.Wrap
                        text: Ui.text(root.cycleHeading)
                    }

                    Flow {
                        id: hint
                        objectName: "layouts-reorder-hint"
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        Layout.preferredWidth: implicitWidth
                        Layout.alignment: Qt.AlignVCenter
                        visible: root.hintNode !== null
                        spacing: Ui.space(root.hintNode ? root.hintNode.gap : null)
                        Accessible.role: Accessible.StaticText
                        Accessible.name: root.hintNode ? (root.hintNode.accessibleName ?? "") : ""

                        Repeater {
                            model: root.hintNode ? root.hintNode.children : []
                            Loader {
                                id: part
                                required property var modelData
                                sourceComponent: modelData.keycap ? hintKeycap : hintText

                                Component {
                                    id: hintKeycap
                                    Keycap {
                                        objectName: part.modelData.id
                                        cap: root.drawn.keycap
                                        text: Ui.text(part.modelData)
                                        Accessible.ignored: hint.Accessible.name !== ""
                                    }
                                }

                                Component {
                                    id: hintText
                                    QQC2.Label {
                                        width: Math.min(implicitWidth, hint.width)
                                        text: Ui.text(part.modelData)
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        font: Kirigami.Theme.smallFont
                                        color: Ui.mutedText
                                        Accessible.ignored: hint.Accessible.name !== ""
                                    }
                                }
                            }
                        }
                    }
                }

                // One row per layout of the cycle: its number, its picture, its name and where
                // it is in use. The row of the layout the card shows is the checked one.
                CardFrame {
                    id: galleryFrame
                    objectName: "layouts-gallery"
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    Layout.preferredWidth: parent.stacked ? -1 : 1
                    Layout.maximumWidth: parent.columnMaxWidth
                    Layout.fillHeight: !parent.stacked && parent.stretch
                    Layout.row: parent.cells.gallery.row
                    Layout.column: parent.cells.gallery.column
                    padding: 0
                    clip: true
                    // The rows live in a Flickable, which has no height of its own: without
                    // this the stacked list collapses to nothing.
                    implicitHeight: galleryColumn.implicitHeight

                    // the list is a bordered card like the detail beside it.
                    background: Rectangle {
                        radius: root.drawn ? root.drawn.card.radius : Translation.measureCardRadius
                        color: Ui.surfaceBackground
                        border.width: root.drawn ? root.drawn.card.borderWidth : Translation.measureCardBorder
                        border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutline)
                    }

                    // One row per layout of the cycle: its grip, its picture, its name and where it
                    // is in use. The row of the layout the card shows is the checked one.
                    Flickable {
                    objectName: "layouts-cycle-scroll"
                    anchors.fill: parent
                    interactive: false
                    contentWidth: width
                    contentHeight: galleryColumn.implicitHeight
                    clip: true
                    ColumnLayout {
                        id: galleryColumn
                        width: parent.width
                        spacing: Translation.spacingNone

                        Repeater {
                            model: root.cards

                            QQC2.ItemDelegate {
                                id: row

                                required property var modelData
                                required property int index
                                readonly property string nodeId: modelData.id
                                readonly property var gripNode: Ui.part(modelData, "grip")
                                // Set by Escape during a drag: letting go then drops nothing.
                                property bool dragCancelled: false
                                readonly property var picture: Ui.part(modelData, "preview")
                                readonly property var copy: Ui.part(modelData, "copy")

                                objectName: "layout-card-" + modelData.key
                                // The rows are stops of the Tab chain, as the area cards are:
                                // ItemDelegate takes no Tab focus on its own.
                                focusPolicy: Qt.StrongFocus
                                Layout.fillWidth: true
                                Layout.minimumWidth: 0
                                // The row shown takes the selection fill; a click only shows it,
                                // the page answers.
                                checked: modelData.checked === true
                                leftPadding: Translation.spacingControlPadV
                                rightPadding: Translation.spacingControlPadV
                                topPadding: Translation.spacingControlPadV
                                bottomPadding: Translation.spacingControlPadV
                                Accessible.name: modelData.accessibleName ?? modelData.text
                                Accessible.selected: checked
                                // The click draws the page again; the row drawn for the same
                                // node then takes the keys its moves are bound to.
                                onClicked: {
                                    const panel = root, page = body, id = row.nodeId;
                                    layouts.press(id);
                                    Qt.callLater(() => panel.nodeItem(page, id)?.forceActiveFocus());
                                }
                                // The sequences the core declares move the row's layout; Escape
                                // during a drag cancels it, ahead of the window's own Escape.
                                Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Escape && grip.Drag.active
                                Keys.onPressed: event => {
                                    if (event.key === Qt.Key_Escape && grip.Drag.active) {
                                        row.dragCancelled = true;
                                        grip.Drag.cancel();
                                        event.accepted = true;
                                        return;
                                    }
                                    const arrow = event.key === Qt.Key_Up ? "Up" : event.key === Qt.Key_Down ? "Down" : "";
                                    if (arrow === "")
                                        return;
                                    const held = (event.modifiers & Qt.ControlModifier ? "Ctrl+" : "")
                                        + (event.modifiers & Qt.ShiftModifier ? "Shift+" : "")
                                        + (event.modifiers & Qt.AltModifier ? "Alt+" : "")
                                        + (event.modifiers & Qt.MetaModifier ? "Meta+" : "") + arrow;
                                    if (held === layouts.moveOrderUpShortcut()) {
                                        layouts.moveOrderUp(row.nodeId);
                                        event.accepted = true;
                                    } else if (held === layouts.moveOrderDownShortcut()) {
                                        layouts.moveOrderDown(row.nodeId);
                                        event.accepted = true;
                                    }
                                }

                                // The row takes the row the reader drops on it: the dropped row
                                // lands at its place.
                                DropArea {
                                    id: dropArea

                                    readonly property var dragged: containsDrag && drag.source && drag.source !== row && drag.source.nodeId !== undefined ? drag.source : null
                                    anchors.fill: parent
                                    onDropped: drop => {
                                        const source = drop.source;
                                        if (!source || source === row || source.nodeId === undefined)
                                            return;
                                        layouts.dropOnto(source.nodeId, row.nodeId);
                                    }
                                }

                                // Where the dragged row would land: a line at the edge of this
                                // row it would take, the top when it comes from below.
                                Rectangle {
                                    objectName: "layout-drop-line-" + row.modelData.key
                                    visible: dropArea.dragged !== null
                                    z: 1
                                    x: 0
                                    width: row.width
                                    height: Translation.measureDropLine
                                    y: dropArea.dragged !== null && dropArea.dragged.index > row.index ? 0 : row.height - height
                                    color: Ui.accentColor
                                    Accessible.ignored: true
                                }

                                background: Rectangle {
                                    color: row.checked ? Ui.selectionColor : (row.hovered ? Qt.alpha(Kirigami.Theme.textColor, Translation.opacityHover) : "transparent")
                                    border.width: row.visualFocus ? Translation.measureCardBorder : 0
                                    border.color: Kirigami.Theme.highlightColor

                                    Kirigami.Separator {
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.bottom: parent.bottom
                                    }
                                }

                                contentItem: RowLayout {
                                    spacing: Translation.spacingControlPadV

                                    // The handle that drags the row.
                                    Item {
                                        visible: row.gripNode !== null
                                        Layout.preferredWidth: Translation.iconSmall
                                        Layout.preferredHeight: Translation.iconSmall
                                        Layout.alignment: Qt.AlignVCenter
                                        Kirigami.Icon {
                                            id: grip

                                            objectName: "layout-grip-" + row.modelData.key
                                            // Sized, not anchored: the drag moves the grip and resets it home after.
                                            width: parent.width
                                            height: parent.height
                                            source: Ui.symbol(row.gripNode ? row.gripNode.symbol : "")
                                            // A theme without the Breeze handle draws the freedesktop one, not a blank.
                                            fallback: Ui.symbol("gripfallback")
                                            isMask: true
                                            color: Qt.alpha(Ui.textColor, Translation.opacityDescription)
                                            Accessible.ignored: true
                                            // The drag is driven here, not bound: the move happens only on Drag.drop().
                                            Drag.source: row
                                            Drag.hotSpot.x: width / 2
                                            Drag.hotSpot.y: height / 2
                                            DragHandler {
                                                onActiveChanged: {
                                                    if (active) {
                                                        row.dragCancelled = false;
                                                        row.forceActiveFocus();
                                                        grip.Drag.active = true;
                                                    } else {
                                                        if (!row.dragCancelled)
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
                                        }
                                    }

                                    // The layout's own drawing: a slot, the picture is not the page's.
                                    Image {
                                        id: thumb

                                        objectName: "layout-preview-" + row.modelData.key
                                        // The thumbnail keeps the room the name beside it needs: one fixed column of the row, as
                                        // wide as the core caps it.
                                        readonly property real reserve: row.picture && row.picture.preview && row.picture.preview.capWidth ? row.picture.preview.capWidth : Translation.measureThumbWidth
                                        // The "+N" badge of the windows that lie under another one,
                                        // placed from the plan the core settled.
                                        readonly property var plan: row.picture && row.picture.preview ? row.picture.preview.picturePlanSettled : null
                                        readonly property var badge: plan ? plan.badge : null
                                        readonly property real ratio: width / reserve
                                        readonly property real unit: plan ? plan.fit.scale * ratio : 0
                                        Layout.preferredWidth: reserve
                                        Layout.minimumWidth: reserve
                                        Layout.maximumWidth: reserve
                                        Layout.alignment: Qt.AlignTop
                                        Layout.preferredHeight: width * (row.picture && row.picture.preview ? row.picture.preview.aspect : 0)
                                        fillMode: Image.PreserveAspectFit
                                        // The vector is drawn at the size it is shown, not shrunk from a larger raster: strokes and gaps survive.
                                        sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
                                        visible: row.picture !== null
                                        source: row.picture ? root.previewSource(row.picture.key, root.model, root.dark) : ""
                                        Accessible.ignored: true

                                        HiddenBadge {
                                            badge: thumb.badge
                                            palette: root.drawn ? root.drawn.palette[root.dark ? "dark" : "light"] : null
                                            unit: thumb.unit
                                            x: thumb.badge ? thumb.plan.fit.left * thumb.ratio + thumb.badge.corner[0] * thumb.unit - width : 0
                                            y: thumb.badge ? thumb.plan.fit.top * thumb.ratio + thumb.badge.corner[1] * thumb.unit - height : 0
                                        }
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                        Layout.alignment: Qt.AlignVCenter
                                        spacing: Translation.spacingNone

                                        QQC2.Label {
                                            objectName: "layout-name-" + row.modelData.key
                                            Layout.fillWidth: true
                                            Layout.minimumWidth: 0
                                            wrapMode: Text.Wrap
                                            elide: Text.ElideNone
                                            font.weight: Font.DemiBold
                                            text: Ui.text(Ui.part(row.copy, "name"))
                                            Accessible.ignored: true
                                        }

                                        // Where the layout is in use, while it is.
                                        QQC2.Label {
                                            objectName: "layout-in-use-" + row.modelData.key
                                            Layout.fillWidth: true
                                            Layout.minimumWidth: 0
                                            visible: Ui.part(row.copy, "in-use") !== null
                                            wrapMode: Text.Wrap
                                            elide: Text.ElideRight
                                            font: Kirigami.Theme.smallFont
                                            color: root.drawn ? root.drawn.palette[root.dark ? "dark" : "light"].windowStroke : Ui.accentColor
                                            text: Ui.text(Ui.part(row.copy, "in-use"))
                                            Accessible.ignored: true
                                        }
                                    }
                                }
                            }
                        }

                        // What puts another layout in the cycle: Link row with its
                        // plus, directly under the list.
                        QQC2.ItemDelegate {
                            id: addButton

                            objectName: "layouts-add"
                            // A stop of the Tab chain, as the cycle rows are.
                            focusPolicy: Qt.StrongFocus
                            readonly property string nodeId: root.add ? root.add.id : ""
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            visible: root.add !== null
                            topPadding: Translation.spacingControlPadV
                            bottomPadding: Translation.spacingControlPadV
                            leftPadding: Translation.spacingControlPadH
                            rightPadding: Translation.spacingControlPadH
                            text: Ui.text(root.add)
                            Accessible.name: text
                            onClicked: layouts.press(root.add.id)

                            // The last row's divider already sits above it; the control's own fill is a grey band.
                            background: Rectangle {
                                color: addButton.hovered ? Qt.alpha(Kirigami.Theme.textColor, Translation.opacityHover) : "transparent"
                            }

                            contentItem: RowLayout {
                                spacing: Translation.spacingRelated

                                Kirigami.Icon {
                                    source: root.iconFor(root.add ? root.add.symbol : "")
                                    color: Kirigami.Theme.linkColor
                                    isMask: true
                                    implicitWidth: Translation.iconSmall
                                    implicitHeight: Translation.iconSmall
                                }

                                QQC2.Label {
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                    // The link is a third of the page in a narrow window: a long text wraps.
                                    wrapMode: Text.Wrap
                                    font.weight: Font.DemiBold
                                    color: Kirigami.Theme.linkColor
                                    text: addButton.text
                                    Accessible.ignored: true
                                }
                            }
                        }

                        Item {
                            Layout.fillHeight: true
                        }
                    }
                    }
                }

                // The card of the layout shown: its picture with the stepper of the sample
                // windows, its name with the tag of where it is in use, what it does, the button
                // that puts it in use, the main pane, and the buttons that move it or take it out.
                CardFrame {
                    id: detail

                    objectName: "layouts-detail"
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    Layout.preferredWidth: parent.stacked ? -1 : 1
                    Layout.maximumWidth: parent.columnMaxWidth
                    // The card spans the height of the cycle box beside it.
                    Layout.fillHeight: !parent.stacked && parent.stretch
                    Layout.column: parent.cells.detail.column
                    Layout.row: parent.cells.detail.row
                    visible: root.detail !== null
                    padding: root.drawn ? root.drawn.detail.padding : Ui.space(root.detail ? root.detail.pad : null)

                    // the card is drawn with the card values of tessera-ui.
                    background: Rectangle {
                        radius: root.drawn ? root.drawn.card.radius : Translation.measureCardRadius
                        color: Ui.surfaceBackground
                        border.width: root.drawn ? root.drawn.card.borderWidth : Translation.measureCardBorder
                        border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutline)
                    }

                    readonly property var picture: Ui.part(root.detail, "preview")
                    readonly property var prevBar: Ui.part(root.detail, "prev-bar")
                    readonly property var sample: Ui.part(Ui.part(root.detail, "prev-bar"), "sample-windows")
                    readonly property var head: Ui.part(root.detail, "head")
                    readonly property var knobs: Ui.part(root.detail, "main-area")
                    readonly property var actions: Ui.part(root.detail, "actions")

                    ColumnLayout {
                        anchors.fill: parent
                        spacing: root.drawn ? root.drawn.detail.gap : Ui.space(root.detail ? root.detail.gap : null)

                        // The layout's own drawing, as big preview.
                        Image {
                            objectName: "layout-detail-preview"
                            Layout.fillWidth: true
                            Layout.maximumWidth: detail.picture && detail.picture.preview && detail.picture.preview.capWidth ? detail.picture.preview.capWidth : Number.POSITIVE_INFINITY
                            Layout.alignment: Qt.AlignHCenter
                            Layout.preferredHeight: width * (detail.picture && detail.picture.preview ? detail.picture.preview.aspect : 0)
                            fillMode: Image.PreserveAspectFit
                            // The vector is drawn at the size it is shown, not shrunk from a larger raster: strokes and gaps survive.
                            sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
                            visible: detail.picture !== null
                            source: detail.picture ? root.detailPreviewSource(detail.picture.key, root.model, root.dark) : ""
                            Accessible.ignored: true
                        }

                        // How many sample windows the picture opens, as a stepper of its own.
                        RowLayout {
                            objectName: "layouts-sample-row"
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            visible: detail.sample !== null
                            spacing: detail.prevBar && detail.prevBar.gap ? Ui.space(detail.prevBar.gap) : Translation.spacingRelated

                            QQC2.Label {
                                objectName: "layouts-sample-label"
                                Layout.fillWidth: true
                                // Shrinks below its text so the row wraps and fits a narrow card.
                                Layout.minimumWidth: 0
                                text: detail.sample ? detail.sample.text : ""
                                wrapMode: Text.Wrap
                                Accessible.ignored: true
                            }

                            Stepper {
                                id: sampleSpin

                                objectName: "layout-sample-value"
                                readonly property string nodeId: detail.sample ? detail.sample.id : ""
                                enabled: detail.sample ? detail.sample.enabled : false
                                editable: true
                                from: detail.sample && detail.sample.number ? detail.sample.number.low : 0
                                to: detail.sample && detail.sample.number ? detail.sample.number.high : 0
                                stepSize: detail.sample && detail.sample.number ? detail.sample.number.step : 1
                                Accessible.name: detail.sample ? detail.sample.text : ""
                                onValueModified: root.number(sampleSpin.nodeId, value)
                                Binding on value {
                                    value: detail.sample && detail.sample.number ? detail.sample.number.value : 0
                                    when: detail.sample !== null && detail.sample.number !== null
                                    restoreMode: Binding.RestoreNone
                                }
                            }
                        }

                        // The name of the layout with the tag of where it is in use, what it
                        // does, and the button that puts it in use while it is not.
                        ColumnLayout {
                            objectName: "layout-detail-head"
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            visible: detail.head !== null
                            spacing: Translation.spacingTight

                            // The name, then the tag of where it is in use beside it while both fit; a long name ends in an ellipsis.
                            RowLayout {
                                objectName: "layout-detail-heading"
                                Layout.fillWidth: true
                                Layout.minimumWidth: 0
                                spacing: Translation.spacingRelated

                                QQC2.Label {
                                    objectName: "layout-detail-title"
                                    // The tag keeps its width; a longer name gives way to it and wraps.
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                    // A longer name wraps to the next line instead of being cut,
                                    // as the prototype's title does; the tag stays beside it.
                                    wrapMode: Text.WordWrap
                                    font.pointSize: Translation.fontPointSizeCardTitle
                                    font.weight: Font.Bold
                                    color: Kirigami.Theme.textColor
                                    text: Ui.text(Ui.part(Ui.part(detail.head, "heading"), "title"))
                                    Accessible.role: Accessible.Heading
                                    Accessible.name: text
                                }

                                // Where the layout is in use, as the tag under its name.
                                Pill {
                                    id: useTag
                                    objectName: "layout-detail-badge"
                                    readonly property var badge: Ui.part(Ui.part(detail.head, "heading"), "badge")
                                    visible: badge !== null
                                    text: Ui.text(badge)
                                    tone: root.drawn ? root.drawn.palette[root.dark ? "dark" : "light"].windowStroke : Ui.accentColor
                                }

                            }

                            QQC2.Label {
                                objectName: "layout-detail-description"
                                Layout.fillWidth: true
                                visible: Ui.part(detail.head, "description") !== null
                                wrapMode: Text.Wrap
                                text: Ui.text(Ui.part(detail.head, "description"))
                                color: Ui.mutedText
                                Accessible.name: text
                            }

                            QQC2.Button {
                                objectName: "layout-use"
                                readonly property var useRow: Ui.part(detail.head, "use-row")
                                readonly property var node: useRow ? Ui.part(useRow, "use") : null
                                Layout.alignment: Qt.AlignLeft
                                visible: node !== null
                                highlighted: true
                                text: node ? node.text : ""
                                Accessible.name: text
                                onClicked: layouts.press(node.id)
                            }
                        }

                        Kirigami.Separator {
                            Layout.fillWidth: true
                            visible: detail.knobs !== null
                        }

                        // The controls of the main pane: the heading, the count as a stepper and
                        // the size as a slider with its value and unit apart. The controls are
                        // direct children of this column so their y is in the same space as the
                        // heading's, which the tests read.
                        ColumnLayout {
                            id: knobsColumn
                            objectName: "layout-detail-knobs"
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            Layout.maximumWidth: detail.width - detail.leftPadding - detail.rightPadding
                            visible: detail.knobs !== null
                            spacing: Translation.spacingTight

                            readonly property var countNode: Ui.parts(detail.knobs, "row").find(n => n.key === "session.main-pane-count") ?? null
                            readonly property var ratioNode: Ui.parts(detail.knobs, "row").find(n => n.key === "session.main-pane-ratio") ?? null

                            QQC2.Label {
                                objectName: "layout-detail-knobs-title"
                                Layout.fillWidth: true
                                Layout.minimumWidth: 0
                                text: Ui.text(Ui.part(detail.knobs, "heading"))
                                font.pointSize: Translation.fontPointSizeKey
                                font.weight: Font.DemiBold
                                color: Ui.mutedText
                                Accessible.ignored: true
                            }

                            Repeater {
                                model: knobsColumn.countNode ? [knobsColumn.countNode] : []

                                RowLayout {
                                    required property var modelData
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                    spacing: Translation.spacingRelated

                                    QQC2.Label {
                                        objectName: "layout-knob-session.main-pane-count-label"
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                        wrapMode: Text.Wrap
                                        text: modelData.text
                                        Accessible.ignored: true
                                    }

                                    Stepper {
                                        objectName: "layout-knob-session.main-pane-count"
                                        Layout.alignment: Qt.AlignVCenter
                                        Layout.minimumWidth: 0
                                        Layout.maximumWidth: detail.width / 2
                                        enabled: modelData.enabled
                                        editable: true
                                        from: modelData.number ? modelData.number.low : 0
                                        to: modelData.number ? modelData.number.high : 0
                                        stepSize: modelData.number ? modelData.number.step : 1
                                        Accessible.name: modelData.text
                                        onValueModified: root.number(modelData.id, value)
                                        Binding on value {
                                            value: modelData.number ? modelData.number.value : 0
                                            when: modelData.number !== null
                                            restoreMode: Binding.RestoreNone
                                        }
                                    }
                                }
                            }

                            Repeater {
                                model: knobsColumn.ratioNode ? [knobsColumn.ratioNode] : []

                                // Slider line: the label with its value at the
                                // right, then the slider across the whole width of the card.
                                ColumnLayout {
                                    required property var modelData
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                    spacing: Translation.spacingTight

                                    RowLayout {
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                        spacing: Translation.spacingRelated

                                        QQC2.Label {
                                            objectName: "layout-knob-session.main-pane-ratio-label"
                                            Layout.fillWidth: true
                                            Layout.minimumWidth: 0
                                            wrapMode: Text.Wrap
                                            text: modelData.text
                                            Accessible.ignored: true
                                        }

                                        // The value of a slider line reads with its unit beside
                                        // the label, never inside the knob.
                                        QQC2.Label {
                                            objectName: "layout-knob-session.main-pane-ratio-unit"
                                            visible: modelData.number !== null
                                            text: modelData.number ? modelData.number.value + " " + Ui.tr("ui-unit-percent") : ""
                                            Accessible.ignored: true
                                        }
                                    }

                                    RatioSlider {
                                        objectName: "layout-knob-session.main-pane-ratio-slider"
                                        fill: root.drawn ? root.drawn.palette[root.dark ? "dark" : "light"].accent : Kirigami.Theme.highlightColor
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                        enabled: modelData.enabled
                                        from: modelData.number ? modelData.number.low : 0
                                        to: modelData.number ? modelData.number.high : 0
                                        stepSize: modelData.number ? modelData.number.step : 1
                                        Accessible.name: modelData.text
                                        onMoved: root.number(modelData.id, Math.round(value))
                                        Binding on value {
                                            value: modelData.number ? modelData.number.value : 0
                                            when: modelData.number !== null
                                            restoreMode: Binding.RestoreNone
                                        }
                                    }
                                }
                            }

                            QQC2.Label {
                                objectName: "layout-no-main-pane"
                                Layout.fillWidth: true
                                readonly property var reason: Ui.part(detail.knobs, "no-main-pane") ?? Ui.part(detail.knobs, "main-pane-not-in-use")
                                visible: reason !== null
                                wrapMode: Text.Wrap
                                text: Ui.text(reason)
                                font: Kirigami.Theme.smallFont
                                color: Ui.mutedText
                            }

                            // Presets of the ratio: the core's checked chip, and the core sets the size on a press.
                            Flow {
                                objectName: "layout-ratio-presets"
                                Layout.fillWidth: true
                                spacing: Translation.spacingTight
                                visible: knobsColumn.ratioNode !== null
                                Repeater {
                                    model: knobsColumn.ratioNode ? Ui.parts(Ui.part(detail.knobs, "ratio-presets"), "chip") : []
                                    OutlineButton {
                                        id: presetChip
                                        required property var modelData
                                        radius: root.drawn ? root.drawn.pill.radius : height / 2
                                        face: Kirigami.Theme.backgroundColor
                                        objectName: "layout-ratio-preset-" + modelData.key
                                        implicitWidth: implicitContentWidth + 2 * Translation.spacingRelated
                                        readonly property bool selected: modelData.checked === true
                                        implicitHeight: Translation.measureSegmentHeight
                                        font.pointSize: Translation.fontPointSizeBody
                                        text: modelData.text
                                        checked: selected
                                        Accessible.name: modelData.text
                                        Accessible.checked: selected
                                        enabled: modelData.enabled
                                        onClicked: root.press(modelData.id)
                                    }
                                }
                            }

                            // The settings of the main pane that are not of the layout shown (the
                            // resize step), as the core puts them at the end of the controls.
                            Repeater {
                                model: Ui.parts(Ui.part(detail.knobs, "step"), "row")

                                NumberRow {
                                    id: stepRow

                                    required property var modelData
                                    readonly property var control: Ui.part(modelData, "control")
                                    readonly property var number: control ? control.number : null
                                    readonly property var refusal: Ui.part(modelData, "error")
                                    // The key a search answer names the row by.
                                    readonly property string anchorKey: modelData.key

                                    objectName: "layout-knob-" + modelData.key
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                    leftPadding: 0
                                    rightPadding: 0
                                    card: true
                                    plain: true
                                    enabled: control !== null && control.enabled
                                    label: Ui.text(modelData)
                                    description: Ui.text(Ui.part(modelData, "description"))
                                    unit: Ui.text(Ui.part(modelData, "unit"))
                                    unitObjectName: objectName + "-unit"
                                    from: number ? number.low : 0
                                    to: number ? number.high : 0
                                    typed: number ? (number.draft ?? String(number.value)) : ""
                                    status: refusal ? Kirigami.MessageType.Error : Kirigami.MessageType.Information
                                    statusMessage: Ui.text(refusal)
                                    Accessible.name: label
                                    Accessible.description: refusal ? statusMessage : description
                                    onValueModified: root.number(control.id, value)
                                    onTextEdited: text => layouts.edit(control.id, text)
                                    onEscaped: {
                                        if (!root.rowsModel.escape())
                                            Window.window.close();
                                    }

                                    Binding on value {
                                        value: stepRow.number ? stepRow.number.value : 0
                                        when: stepRow.number !== null
                                        restoreMode: Binding.RestoreNone
                                    }
                                }
                            }
                        }

                        Kirigami.Separator {
                            Layout.fillWidth: true
                            visible: detail.actions !== null
                        }

                        // The menu that moves the layout shown in the cycle, then the button that
                        // takes it out.
                        RowLayout {
                            objectName: "layout-detail-actions"
                            Layout.fillWidth: true
                            visible: detail.actions !== null
                            spacing: Translation.spacingTight

                            Component {
                                id: toolDelegate

                                QQC2.ToolButton {
                                    required property var modelData
                                    readonly property string nodeId: modelData.id
                                    objectName: "layout-" + modelData.name
                                    enabled: modelData.enabled
                                    // No `text` here: the desktop style paints a button's own text under
                                    // the content item, so the label would draw twice, offset.
                                    Accessible.name: modelData.accessibleName ?? modelData.text
                                    QQC2.ToolTip.text: Accessible.name
                                    QQC2.ToolTip.visible: hovered
                                    onClicked: layouts.press(nodeId)

                                    contentItem: RowLayout {
                                        spacing: Translation.spacingTight

                                        Kirigami.Icon {
                                            objectName: parent.parent.objectName + "-icon"
                                            source: root.iconFor(modelData.symbol ?? "")
                                            isMask: true
                                            color: enabled ? Kirigami.Theme.textColor : Kirigami.Theme.disabledTextColor
                                            implicitWidth: Translation.iconSmall
                                            implicitHeight: Translation.iconSmall
                                        }

                                        QQC2.Label {
                                            objectName: parent.parent.objectName + "-label"
                                            text: modelData.text
                                            color: enabled ? Kirigami.Theme.textColor : Kirigami.Theme.disabledTextColor
                                            Accessible.ignored: true
                                        }
                                    }
                                }
                            }

                            // The Move menu stands at the left, the button that takes the layout
                            // out at the right.
                            Repeater {
                                model: detail.actions && Ui.part(detail.actions, "tools") ? Ui.part(detail.actions, "tools").children : []

                                ChoiceBox {
                                    required property var modelData
                                    readonly property string nodeId: modelData.id
                                    objectName: "layout-" + modelData.name
                                    enabled: modelData.enabled
                                    displayText: modelData.text
                                    Accessible.name: modelData.accessibleName || displayText
                                    model: modelData.options ? modelData.options.map(option => option.text) : []
                                    currentIndex: -1
                                    onActivated: index => {
                                        layouts.choose(nodeId, index);
                                        currentIndex = -1;
                                    }
                                }
                            }

                            Item {
                                Layout.fillWidth: true
                            }

                            Repeater {
                                delegate: toolDelegate
                                model: detail.actions && Ui.part(detail.actions, "remove") ? [Ui.part(detail.actions, "remove")] : []
                            }
                        }
                    }
                }
            }
        }

        // Why a change of the cycle or of the main pane was refused.
        QQC2.Label {
            objectName: "layouts-gallery-error"
            Layout.fillWidth: true
            visible: root.galleryError !== null
            wrapMode: Text.Wrap
            color: Kirigami.Theme.negativeTextColor
            text: Ui.text(root.galleryError)
            Accessible.role: Accessible.AlertMessage
            Accessible.name: text
        }

        // "Where to use": the switches, then the table of the areas and the monitors.
        WhereToUse {
            where: root.where
            table: root.table
            head: root.head
            compact: root.compact
            controller: layouts
        }

        // The rows of the model that belong to this page, after the parts the panel draws itself.
        FormListCard {
            Layout.fillWidth: true
            ListView {
                id: rowList

                objectName: "layouts-rows"
                Layout.fillWidth: true
                Layout.preferredHeight: contentHeight
                interactive: false
                // Every row exists, so the accessibility tree and the tests see them all.
                cacheBuffer: 1000000
                // Rows of one group touch: the card behind them is one piece (CardSegment).
                spacing: Translation.spacingNone
                reuseItems: false
                model: root.rowsModel

                delegate: RowDelegate {
                    rowsModel: root.rowsModel
                    formRows: true
                    folds: root.folds
                    onFoldPressed: id => root.press(id)
                }
            }
        }

        // The heading over the folds of the section's behavior.
        GroupHeading {
            objectName: "layouts-behavior"
            Layout.fillWidth: true
            visible: root.behavior !== null
            title: Ui.text(Ui.part(root.behavior, "heading"))
        }

        // The folder of the reader's own layouts, the third group of "Behavior": a plain group
        // of the tree under its heading; the button sends the press the GTK button sends.
        GroupHeading {
            objectName: "layouts-custom-heading"
            Layout.fillWidth: true
            visible: root.customFold !== null
            title: Ui.text(Ui.part(root.customFold, "heading"))
        }

        FormListCard {
            Layout.fillWidth: true
            visible: root.customFold !== null

            // The reader's own layouts in the folder, one row each: the file's name over the
            // error it fails with, or its state.
            Repeater {
                model: Ui.parts(Ui.part(root.customFold, "card"), "script")

                InfoRow {
                    required property var modelData
                    readonly property var statusNode: Ui.part(modelData, "status")
                    objectName: "layouts-custom-script-" + (modelData.key ?? "")
                    Layout.fillWidth: true
                    formRow: true
                    enabled: modelData.enabled
                    text: Ui.text(modelData)
                    body: Ui.text(Ui.part(modelData, "error")) || Ui.text(statusNode)
                    // The valid status draws the core's tag pill; an error keeps the muted label.
                    tagPill: statusNode && statusNode.tag ? statusNode.tag : null
                    Accessible.name: text
                    Accessible.description: body
                }
            }

            ButtonRow {
                objectName: "layouts-custom-folder"
                readonly property var folderRow: Ui.part(Ui.part(root.customFold, "card"), "row")
                readonly property var folderButton: Ui.part(folderRow, "control")
                Layout.fillWidth: true
                drawn: root.drawn
                formRow: true
                label: Ui.text(folderRow) || TextCatalog.tr("ui-layouts-folder-label")
                description: Ui.text(Ui.part(folderRow, "description"))
                buttonText: Ui.text(folderButton)
                text: buttonText
                Accessible.name: label
                Accessible.description: description
                onClicked: root.press(folderButton.id)
            }

            // The JS Studio helper: its title and line, the segmented tabs of the command, then
            // the command and the button that copies it. Each press goes to the core, which
            // answers with the command of the tab, or with the text to copy.
            FieldRow {
                id: cliRow
                readonly property var cli: Ui.part(Ui.part(root.customFold, "card"), "cli")
                readonly property var tabs: Ui.part(cli, "tabs") ? Ui.part(cli, "tabs").children.filter(child => child.kind === "Chip") : []
                readonly property var command: Ui.part(Ui.part(cli, "row"), "command")
                readonly property var copy: Ui.part(Ui.part(cli, "row"), "copy")
                objectName: "layouts-cli"
                visible: cli !== null
                Layout.fillWidth: true
                formRow: true
                stacked: true
                fillField: true
                label: Ui.text(cli)
                description: Ui.text(Ui.part(cli, "description"))
                focusPolicy: Qt.NoFocus
                Accessible.name: label
                Accessible.description: description

                ColumnLayout {
                    parent: cliRow.fieldHost
                    Layout.fillWidth: true
                    spacing: Translation.spacingTight

                    Rectangle {
                        objectName: "layouts-cli-tabs"
                        Layout.fillWidth: true
                        implicitHeight: cliTabs.implicitHeight + 2 * Translation.measureControlBorder
                        color: Ui.surfaceBackground
                        radius: Translation.measureControlRadius
                        border.width: Translation.measureControlBorder
                        border.color: Ui.borderColor
                        Accessible.role: Accessible.Grouping

                        RowLayout {
                            id: cliTabs
                            anchors.fill: parent
                            anchors.margins: Translation.measureControlBorder
                            spacing: Translation.spacingNone

                            Repeater {
                                model: cliRow.tabs

                                QQC2.Button {
                                    required property var modelData
                                    objectName: "layouts-cli-tab-" + (modelData.key ?? "")
                                    Layout.fillWidth: true
                                    flat: true
                                    checkable: true
                                    checked: modelData.checked === true
                                    text: Ui.text(modelData)
                                    background: Rectangle {
                                        radius: Translation.measureControlRadius
                                        color: parent.checked ? Qt.alpha(Ui.accentColor, Translation.opacityChipOnFill) : "transparent"
                                        border.width: parent.checked ? Translation.measureControlBorder : 0
                                        border.color: Ui.accentColor
                                    }
                                    Accessible.name: text
                                    Accessible.checked: checked
                                    onClicked: root.press(modelData.id)
                                }
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Translation.spacingTight

                        QQC2.TextField {
                            objectName: "layouts-cli-command"
                            Layout.fillWidth: true
                            readOnly: true
                            selectByMouse: true
                            text: Ui.text(cliRow.command)
                            font: Kirigami.Theme.fixedWidthFont
                            Accessible.name: text
                        }

                        QQC2.Button {
                            objectName: "layouts-cli-copy"
                            visible: cliRow.copy !== null
                            icon.name: cliRow.copy ? Ui.symbol(cliRow.copy.symbol) : ""
                            text: Ui.text(cliRow.copy)
                            Accessible.name: text
                            onClicked: root.press(cliRow.copy.id)
                        }
                    }
                }
            }

            // The refusal of the folder button, next to the button.
            FormCard.FormTextDelegate {
                objectName: "layouts-custom-folder-error"
                Layout.fillWidth: true
                visible: text !== ""
                text: Ui.text(Ui.part(root.customFold, "error"))
                textItem.wrapMode: Text.Wrap
                textItem.elide: Text.ElideNone
                Accessible.name: text
            }
        }
    }
}
