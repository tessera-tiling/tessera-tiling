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
import QtQml.Models
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard
import app.tesseratiling.tessera

QQC2.ScrollView {
    id: root
    component ArtworkImage: Image {
        id: artworkImage
        property var picture
        property url fallback
        property bool lessMotion: Translation.lessMotion
        readonly property var artwork: root.moreContrast ? picture?.preview?.artworkHighContrast ?? null : picture?.preview?.artwork ?? null
        readonly property var track: artwork?.[root.dark ? "dark" : "light"] ?? null
        readonly property int frameCount: !track ? 0 : artwork.loopMs > 0 ? Math.min(track.frames.length, Math.ceil(artwork.loopMs / Math.max(1, artwork.frameMs))) : track.frames.length
        readonly property int loopMs: artwork ? artwork.loopMs : 0
        property int frameIndex: 0
        onArtworkChanged: frameIndex = 0
        onTrackChanged: frameIndex = 0
        source: !track ? fallback : lessMotion || frameIndex >= track.frames.length ? track.still : track.frames[frameIndex]
        Timer {
            interval: artworkImage.artwork ? Math.max(1, artworkImage.artwork.frameMs) : 1
            repeat: true
            running: artworkImage.visible && !artworkImage.lessMotion && artworkImage.track && artworkImage.frameIndex < artworkImage.track.frames.length
            onTriggered: artworkImage.frameIndex = artworkImage.artwork.loopMs > 0
                ? (artworkImage.frameIndex + 1) % artworkImage.frameCount : artworkImage.frameIndex + 1
        }
    }

    component LayoutRows: Item {
        required property var modelData
        required property int index
        // The place of the group among the row groups of the page.
        property int block: index
        readonly property string nodeId: modelData.id
        Layout.fillWidth: true
        function hostFor(id) {
            return card.nodeId && id.startsWith(card.nodeId + "/") ? card : heading;
        }
        Item {
            id: heading
            width: parent.width
        }
        Item {
            id: card
            objectName: "settings-block-" + parent.block
            readonly property string nodeId: Ui.part(parent.modelData, "card")?.id ?? ""
            width: parent.width
        }
    }

    Layout.fillWidth: true
    Layout.fillHeight: true
    contentWidth: availableWidth

    // The tree the controller declares, the values the cards are drawn with, what the last input
    // said and where it sent the focus, and the question the page asked.
    property var model: ({ tree: null, drawn: null, heard: ({ seq: 0, text: "", focus: "" }), dialog: null })
    // Whether the desktop asks for more contrast; the rings of the cycle are then wider.
    property bool moreContrast: Translation.moreContrast
    // The rows of the model that belong to this page (the minimum size, the start, the limits),
    // which the panel draws after its parts; null when the panel is loaded without a window.
    property var rowsModel: null

    // The compact window has no room for the wide form of the page: the columns stack.
    readonly property bool compact: Ui.compact
    // The window the page floats its notices through, read from the root.
    readonly property var host: QQC2.ApplicationWindow.window
    // Whether the window draws a dark theme: the pictures are drawn in the colors of this scheme.
    readonly property bool dark: (host && host.dark) || (Kirigami.Theme.backgroundColor.hslLightness < 0.5)
    readonly property var picturePalette: drawn?.palette?.[dark ? "dark" : "light"] ?? null
    readonly property color pictureStroke: picturePalette?.windowStroke ?? Ui.accentColor

    readonly property var page: model.tree
    readonly property string nodeId: page ? page.id.substring(0, page.id.lastIndexOf("/")) : ""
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
    // The column of the card: the hint, then the card of the layout shown.
    readonly property var shown: Ui.part(split, "shown")
    readonly property var hintNode: Ui.part(shown, "reorder-hint")
    readonly property var gallery: Ui.part(cycle, "gallery")
    // One row per layout of the cycle, in cycle order, then the row that adds one.
    readonly property var cards: Ui.parts(gallery, "card")
    readonly property var add: Ui.part(gallery, "add")
    // The card of the layout the rows show as chosen.
    readonly property var detail: Ui.part(shown, "detail")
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

    function step(id, by, typed) {
        layouts.step(id, by, typed);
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

    // The fill and the focus ring of a row of the cycle, both parallel to the corners of its box.
    component CycleRowGround: Rectangle {
        id: ground

        required property QQC2.ItemDelegate owner
        required property Flickable list
        required property real boxRadius
        required property bool moreContrast
        objectName: owner.objectName + "-ground"
        readonly property real above: owner.y - list.contentY
        readonly property real below: list.height - above - owner.height
        topLeftRadius: StyleCatalog.rowCorner(boxRadius, above)
        topRightRadius: topLeftRadius
        bottomLeftRadius: StyleCatalog.rowCorner(boxRadius, below)
        bottomRightRadius: bottomLeftRadius

        Rectangle {
            objectName: ground.owner.objectName + "-ring"
            anchors.fill: parent
            z: 1
            visible: ground.owner.visualFocus
            color: "transparent"
            radius: StyleCatalog.rowRingCorner(height, ground.boxRadius, Math.min(Math.abs(ground.above), Math.abs(ground.below)))
            border.width: StyleCatalog.ringWidth(ground.moreContrast)
            border.color: Translation.colorFocus
        }
    }

    // The line under a stepper at the end of its range: the stepper says it to a reader.
    component LimitLine: QQC2.Label {
        textFormat: Text.PlainText
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        visible: text !== ""
        wrapMode: Text.Wrap
        font: Kirigami.Theme.smallFont
        color: Ui.mutedText
        Accessible.ignored: true
    }

    // "- N +" box over the native spin box, which holds the number in use. What the reader types
    // and each step go to the core as they are; the box shows the number in use until it answers.
    component Stepper: QQC2.SpinBox {
        id: step

        // The node of the number.
        property string target: ""
        // The reader pressed plus (`by` 1) or minus (`by` -1) while the box reads `typed`: the
        // core decides the number it steps from.
        signal stepped(by: int, typed: string)

        function restore() {
            contentItem.text = Qt.binding(() => step.textFromValue(step.value, step.locale));
        }
        function commit() {
            const typed = contentItem.text;
            restore();
            layouts.edit(target, typed);
        }
        // Sends the step to the core with what the box reads, and shows the core's number again.
        function takeStep(by) {
            const typed = contentItem.text;
            restore();
            step.stepped(by, typed);
        }

        // Does what the core says `key` does in the box; whether it was the box's to take.
        function press(key) {
            const act = layouts.boxAct(key, contentItem.text !== textFromValue(value, locale));
            if (act === "keep")
                commit();
            else if (act === "drop")
                restore();
            else if (act !== "")
                takeStep(act === "up" ? 1 : -1);
            return act !== "";
        }

        textFromValue: value => String(value)
        // The native box would cut a typed number to the range without a word.
        valueFromText: () => step.value
        Keys.priority: Keys.BeforeItem
        Keys.onUpPressed: press("up")
        Keys.onDownPressed: press("down")
        padding: 0
        editable: true
        implicitWidth: Translation.values.measureStepperWidth
        implicitHeight: Translation.values.controlCompact
        contentItem: TextInput {
            objectName: step.objectName + "-field-text"
            text: step.textFromValue(step.value, step.locale)
            font: step.font
            color: Kirigami.Theme.textColor
            horizontalAlignment: Qt.AlignHCenter
            verticalAlignment: Qt.AlignVCenter
            selectByMouse: true
            validator: null
            inputMethodHints: Qt.ImhDigitsOnly
            onAccepted: step.press("return")
            onActiveFocusChanged: {
                if (!activeFocus)
                    step.press("left");
            }
            Keys.onEscapePressed: event => event.accepted = step.press("escape")
        }
        // Not the indicators of the SpinBox: it steps those itself, from the number it holds.
        up.indicator: null
        down.indicator: null
        leftPadding: Translation.values.controlCompact
        rightPadding: Translation.values.controlCompact

        QQC2.AbstractButton {
            z: 1
            x: step.width - width
            width: Translation.values.controlCompact
            height: step.height
            // The focus stays in the box: a click is a step from its text, not the end of typing.
            focusPolicy: Qt.NoFocus
            autoRepeat: true
            enabled: step.enabled && layouts.canStep(step.target, 1, step.contentItem.text)
            opacity: enabled ? 1 : Translation.opacityHint
            Accessible.ignored: true
            onClicked: step.takeStep(1)

            QQC2.Label {
                textFormat: Text.PlainText
                anchors.centerIn: parent
                objectName: step.objectName + "-plus"
                text: "+"
                Accessible.ignored: true
            }
        }
        QQC2.AbstractButton {
            z: 1
            x: 0
            width: Translation.values.controlCompact
            height: step.height
            // The focus stays in the box: a click is a step from its text, not the end of typing.
            focusPolicy: Qt.NoFocus
            autoRepeat: true
            enabled: step.enabled && layouts.canStep(step.target, -1, step.contentItem.text)
            opacity: enabled ? 1 : Translation.opacityHint
            Accessible.ignored: true
            onClicked: step.takeStep(-1)

            QQC2.Label {
                textFormat: Text.PlainText
                anchors.centerIn: parent
                objectName: step.objectName + "-minus"
                text: "\u2212"
                Accessible.ignored: true
            }
        }
        background: Rectangle {
            radius: Translation.measureControlRadius
            color: Ui.surfaceBackground
            border.width: Translation.values.measureCardBorder
            border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutline)
        }
    }

    // Slider: a thick round track filled up to a round handle.
    component RatioSlider: QQC2.Slider {
        id: bar

        // A track and its handle use the same mark, not the labelled action fill.
        required property color fill

        implicitHeight: Translation.iconSmall
        // QQuickSlider handles arrow keys only; Home and End jump to the first and last steps.
        Keys.onPressed: event => {
            if (!enabled)
                return;
            const before = value;
            if (event.key === Qt.Key_Home)
                value = from;
            else if (event.key === Qt.Key_End)
                value = to;
            else
                return;
            event.accepted = true;
            if (value !== before)
                moved();
        }
        background: Rectangle {
            x: bar.leftPadding
            y: bar.topPadding + bar.availableHeight / 2 - height / 2
            width: bar.availableWidth
            height: Translation.values.spacingSymbol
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
            Ui.redraw(body, () => { root.model = next; });
            if (heard)
                root.hear(heard);
        }
    }

    Component.onCompleted: {
        Ui.host = QQC2.ApplicationWindow.window ?? Ui.host;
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
                        textFormat: Text.PlainText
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
                                readonly property string nodeId: modelData?.id ?? ""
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
                                // ItemDelegate takes no Tab focus on its own.
                                focusPolicy: Qt.StrongFocus
                                onClicked: sheet.pressed(card.modelData.id)
                                Accessible.name: card.modelData.text

                                contentItem: ColumnLayout {
                                    spacing: Translation.values.spacingTight

                                    ArtworkImage {
                                        readonly property string nodeId: card.picture?.id ?? ""
                                        picture: card.picture
                                        fallback: card.picture ? root.previewSource(card.picture.key, root.model, root.dark) : ""
                                        fillMode: Image.PreserveAspectFit
                                        retainWhileLoading: true
                                        // The vector is drawn at the size it is shown, not shrunk from a larger raster: strokes and gaps survive.
                                        sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: width * (card.picture && card.picture.preview ? card.picture.preview.aspect : 0)
                                        Accessible.ignored: true
                                    }

                                    QQC2.Label {
                                        textFormat: Text.PlainText
                                        readonly property string nodeId: card.label?.id ?? ""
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
                textFormat: Text.PlainText
                readonly property string nodeId: modelData?.id ?? ""
                required property var modelData
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: Ui.text(modelData)
            }
        }
    }

    // A band the core puts over the cycle: its picture, its lines and the buttons it has. The
    // native message draws the frame and the glyph of a failure; an offer has the tint of a
    // notice. The parts over it stand where the core places them.
    component Band: Item {
        id: bandItem
        property var band: null
        readonly property string nodeId: band ? band.id : ""
        readonly property bool failed: band !== null && band.level === "failure"
        readonly property string text: band ? (band.accessibleName ?? "") : ""
        visible: band !== null
        Accessible.role: failed ? Accessible.AlertMessage : Accessible.StatusBar
        Accessible.name: text

        Kirigami.InlineMessage {
            anchors.fill: parent
            visible: bandItem.failed
            type: Kirigami.MessageType.Error
            Accessible.ignored: true
        }

        Rectangle {
            readonly property var metrics: root.drawn?.notice
            readonly property color tone: root.pictureStroke
            anchors.fill: parent
            visible: !bandItem.failed
            radius: metrics?.radius ?? 0
            color: Qt.tint(Kirigami.Theme.backgroundColor, Qt.alpha(tone, metrics?.fill ?? 0))
            border.width: metrics?.width ?? 0
            border.color: Qt.alpha(tone, metrics?.outline ?? 0)
        }

        // An image cannot be given its implicit size, so the slot around it has it.
        Item {
            id: bandPicture
            readonly property var picture: Ui.part(bandItem.band, "preview")
            readonly property string nodeId: picture?.id ?? ""
            visible: !!picture
            implicitWidth: picture?.preview?.capWidth ?? 0
            implicitHeight: implicitWidth * (picture?.preview?.aspect ?? 0)
            ArtworkImage {
                anchors.fill: parent
                objectName: bandItem.objectName + "-preview"
                picture: bandPicture.picture
                fallback: bandPicture.picture ? root.previewSource(bandPicture.picture.key, root.model, root.dark) : ""
                fillMode: Image.PreserveAspectFit
                retainWhileLoading: true
                sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
                Accessible.ignored: true
            }
        }

        ColumnLayout {
            readonly property var group: Ui.part(bandItem.band, "text")
            readonly property string nodeId: group ? group.id : ""
            Repeater {
                model: Ui.parts(parent.group, "line")
                QQC2.Label {
                    textFormat: Text.PlainText
                    required property var modelData
                    required property int index
                    readonly property string nodeId: modelData.id
                    Layout.fillWidth: true
                    text: Ui.text(modelData)
                    font.weight: ShellActions.bannerLineHeading(bandItem.failed, index) ? Font.DemiBold : Font.Normal
                    color: ShellActions.bannerLineMuted(bandItem.failed, index) ? Ui.mutedText : Kirigami.Theme.textColor
                    wrapMode: Text.Wrap
                    Accessible.ignored: true
                }
            }
        }

        Repeater {
            model: bandItem.band ? bandItem.band.children.filter(item => item.kind === "Button") : []
            QQC2.Button {
                required property var modelData
                readonly property string nodeId: modelData.id
                objectName: bandItem.objectName + "-" + modelData.name
                text: Ui.text(modelData)
                Accessible.name: modelData.accessibleName || text
                enabled: modelData.enabled
                onClicked: root.press(nodeId)
            }
        }
    }

    Item {
        id: body
        readonly property string nodeId: root.page ? root.page.id : ""

        width: root.availableWidth

        // What the last input said (the place a layout took, the layout added or put in use).
        QQC2.Label {
            textFormat: Text.PlainText
            readonly property string nodeId: root.page ? root.page.id + "/said" : ""
            readonly property bool placesItself: true
            objectName: "layout-moved"
            Layout.fillWidth: true
            visible: root.spoken !== ""
            text: root.spoken
            wrapMode: Text.Wrap
            color: Ui.mutedText
            Accessible.role: Accessible.StatusBar
            Accessible.name: text
        }

        // The groups that hold the suggestion and the monitors draw nothing of their own.
        Item {
            readonly property string nodeId: root.suggestion ? Ui.part(root.page, "page-head").id : ""
        }
        Item {
            readonly property string nodeId: Ui.part(Ui.part(root.page, "suggestions"), "card")?.id ?? ""
        }

        Band {
            objectName: "layouts-suggestion"
            band: root.suggestion
        }

        Band {
            objectName: "layouts-failure"
            band: root.failure
        }

        // The solver places the cycle and the detail as siblings. Neither
        // column can redistribute the other column's room during polish.
        Item {
            readonly property string nodeId: root.split?.id ?? ""
            objectName: "layouts-split"
            Layout.fillWidth: true
            visible: root.cycle !== null

            Item {
                readonly property string nodeId: root.cycle?.id ?? ""
                objectName: "layouts-cycle"
                Item {
                    readonly property string nodeId: root.headRow?.id ?? ""
                    id: cycleHeader
                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: root.cycleHeading?.id ?? ""
                        objectName: "layouts-cycle-title"
                        Layout.maximumWidth: cycleHeader.width
                        font.pointSize: Translation.fontPointSizeBody
                        font.weight: Font.DemiBold
                        wrapMode: Text.Wrap
                        text: Ui.text(root.cycleHeading)
                    }
                }

                // One row per layout of the cycle: its number, its picture, its name and where
                // it is in use. The row of the layout the card shows is the checked one.
                CardFrame {
                    readonly property string nodeId: root.gallery?.id ?? ""
                    id: galleryFrame
                    objectName: "layouts-gallery"
                    padding: 0
                    clip: true
                    // The rows live in a Flickable, which has no height of its own: without
                    // this the stacked list collapses to nothing.
                    implicitHeight: galleryColumn.implicitHeight

                    // the list is a bordered card like the detail beside it.
                    background: Rectangle {
                        radius: root.drawn ? root.drawn.card.radius : Translation.values.measureCardRadius
                        color: Ui.surfaceBackground
                        border.width: root.drawn ? root.drawn.card.borderWidth : Translation.values.measureCardBorder
                        border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutline)
                    }

                    // One row per layout of the cycle: its grip, its picture, its name and where it
                    // is in use. The row of the layout the card shows is the checked one.
                    Flickable {
                    id: cycleScroll
                    objectName: "layouts-cycle-scroll"
                    anchors.fill: parent
                    interactive: false
                    contentWidth: width
                    contentHeight: galleryColumn.implicitHeight
                    clip: true
                    Item {
                        id: galleryColumn
                        width: parent.width
                        implicitHeight: childrenRect.height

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
                                leftPadding: Translation.values.spacingControlPadV
                                rightPadding: Translation.values.spacingControlPadV
                                topPadding: Translation.values.spacingControlPadV
                                bottomPadding: Translation.values.spacingControlPadV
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

                                    readonly property var dragged: containsDrag && drag.source && layouts.acceptsRowDrop(drag.source === row, drag.source.nodeId !== undefined) ? drag.source : null
                                    anchors.fill: parent
                                    onDropped: drop => {
                                        const source = drop.source;
                                        if (!source || !layouts.acceptsRowDrop(source === row, source.nodeId !== undefined))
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
                                    height: Translation.values.measureDropLine
                                    y: dropArea.dragged !== null && layouts.markerAtTop(row.index, dropArea.dragged.index ?? row.index) ? 0 : row.height - height
                                    color: Ui.accentColor
                                    Accessible.ignored: true
                                }

                                background: CycleRowGround {
                                    owner: row
                                    list: cycleScroll
                                    moreContrast: root.moreContrast
                                    boxRadius: galleryFrame.background.radius
                                    color: row.checked ? Ui.selectionColor : (row.hovered ? Qt.alpha(Kirigami.Theme.textColor, Translation.opacityHover) : "transparent")

                                    Kirigami.Separator {
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.bottom: parent.bottom
                                    }
                                }

                                contentItem: Item {

                                    // The handle that drags the row.
                                    Item {
                                        readonly property string nodeId: row.gripNode?.id ?? ""
                                        visible: row.gripNode !== null
                                        implicitWidth: Translation.iconSmall
                                        implicitHeight: Translation.iconSmall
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
                                            color: Ui.textColor
                                            opacity: Translation.opacityDescription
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
                                    Item {
                                        readonly property string nodeId: row.picture?.id ?? ""
                                        visible: row.picture !== null
                                        implicitWidth: thumb.reserve
                                        implicitHeight: implicitWidth * (row.picture?.preview?.aspect ?? 0)
                                        ArtworkImage {
                                            anchors.fill: parent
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
                                            fillMode: Image.PreserveAspectFit
                                            retainWhileLoading: true
                                            // The vector is drawn at the size it is shown, not shrunk from a larger raster: strokes and gaps survive.
                                            sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
                                            picture: row.picture
                                            fallback: row.picture ? root.previewSource(row.picture.key, root.model, root.dark) : ""
                                            Accessible.ignored: true

                                            HiddenBadge {
                                                badge: thumb.badge
                                                palette: root.picturePalette
                                                unit: thumb.unit
                                                x: thumb.badge ? thumb.plan.fit.left * thumb.ratio + thumb.badge.corner[0] * thumb.unit - width : 0
                                                y: thumb.badge ? thumb.plan.fit.top * thumb.ratio + thumb.badge.corner[1] * thumb.unit - height : 0
                                            }
                                        }
                                    }

                                    ColumnLayout {
                                        readonly property string nodeId: row.copy?.id ?? ""
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                        Layout.alignment: Qt.AlignVCenter
                                        spacing: Translation.spacingNone

                                        QQC2.Label {
                                            textFormat: Text.PlainText
                                            readonly property string nodeId: Ui.part(row.copy, "name")?.id ?? ""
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
                                            textFormat: Text.PlainText
                                            readonly property string nodeId: Ui.part(row.copy, "in-use")?.id ?? ""
                                            objectName: "layout-in-use-" + row.modelData.key
                                            Layout.fillWidth: true
                                            Layout.minimumWidth: 0
                                            visible: Ui.part(row.copy, "in-use") !== null
                                            wrapMode: Text.Wrap
                                            elide: Text.ElideRight
                                            font: Kirigami.Theme.smallFont
                                            color: root.pictureStroke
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
                            topPadding: Translation.values.spacingControlPadV
                            bottomPadding: Translation.values.spacingControlPadV
                            leftPadding: Translation.values.spacingControlPadH
                            rightPadding: Translation.values.spacingControlPadH
                            text: Ui.text(root.add)
                            Accessible.name: text
                            onClicked: layouts.press(root.add.id)

                            // The last row's divider already sits above it; the control's own fill is a grey band.
                            background: CycleRowGround {
                                owner: addButton
                                list: cycleScroll
                                moreContrast: root.moreContrast
                                boxRadius: galleryFrame.background.radius
                                color: addButton.hovered ? Qt.alpha(Kirigami.Theme.textColor, Translation.opacityHover) : "transparent"
                            }

                            contentItem: RowLayout {
                                spacing: Translation.values.spacingRelated

                                Kirigami.Icon {
                                    source: root.iconFor(root.add ? root.add.symbol : "")
                                    color: Kirigami.Theme.linkColor
                                    isMask: true
                                    implicitWidth: Translation.iconSmall
                                    implicitHeight: Translation.iconSmall
                                }

                                QQC2.Label {
                                    textFormat: Text.PlainText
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

            }

            Item {
                readonly property string nodeId: root.shown?.id ?? ""
                objectName: "layouts-shown"

                // The hint stands over the card; stacked, under the list.
                Flow {
                    readonly property string nodeId: root.hintNode?.id ?? ""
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
                            readonly property string nodeId: modelData?.id ?? ""
                            readonly property int wrapMode: item?.wrapMode ?? Text.NoWrap
                            id: part
                            required property var modelData
                            readonly property var keycap: root.drawn?.keycap
                            sourceComponent: modelData.keycap ? (keycap ? hintKeycap : null) : hintText

                            Component {
                                id: hintKeycap
                                Keycap {
                                    objectName: part.modelData.id
                                    cap: part.keycap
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

                // The card of the layout shown: its picture with the stepper of the sample
                // windows, its name with the tag of where it is in use, what it does, the button
                // that puts it in use, the main pane, and the buttons that move it or take it out.
                CardFrame {
                    readonly property string nodeId: root.detail?.id ?? ""
                    id: detail

                    objectName: "layouts-detail"
                    visible: root.detail !== null
                    padding: root.drawn ? root.drawn.detail.padding : Ui.space(root.detail ? root.detail.pad : null)

                    // the card is drawn with the card values of tessera-ui.
                    background: Rectangle {
                        radius: root.drawn ? root.drawn.card.radius : Translation.values.measureCardRadius
                        color: Ui.surfaceBackground
                        border.width: root.drawn ? root.drawn.card.borderWidth : Translation.values.measureCardBorder
                        border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutline)
                    }

                    readonly property var picture: Ui.part(root.detail, "preview")
                    readonly property var prevBar: Ui.part(root.detail, "prev-bar")
                    readonly property var sample: Ui.part(Ui.part(root.detail, "prev-bar"), "sample-windows")
                    readonly property var head: Ui.part(root.detail, "head")
                    readonly property var knobs: Ui.part(root.detail, "main-area")
                    readonly property var actions: Ui.part(root.detail, "actions")

                    Item {
                        anchors.fill: parent

                        // The layout's own drawing, as big preview.
                        Item {
                            readonly property string nodeId: detail.picture?.id ?? ""
                            visible: detail.picture !== null
                            implicitWidth: detail.picture?.preview?.capWidth || detail.availableWidth
                            implicitHeight: implicitWidth * (detail.picture?.preview?.aspect ?? 0)
                            ArtworkImage {
                                anchors.fill: parent
                                objectName: "layout-detail-preview"
                                fillMode: Image.PreserveAspectFit
                                readonly property bool paintReady: status === Image.Ready
                                retainWhileLoading: true
                                // The vector is drawn at the size it is shown, not shrunk from a larger raster: strokes and gaps survive.
                                sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
                                picture: detail.picture
                                fallback: detail.picture ? root.detailPreviewSource(detail.picture.key, root.model, root.dark) : ""
                                Accessible.ignored: true
                            }
                        }

                        // How many sample windows the picture opens, as a stepper of its own.
                        Item {
                            readonly property string nodeId: detail.prevBar?.id ?? ""
                            objectName: "layouts-sample-row"
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            visible: detail.sample !== null
                            RowLayout {
                                readonly property string nodeId: detail.sample?.id ?? ""
                                spacing: detail.prevBar && detail.prevBar.gap ? Ui.space(detail.prevBar.gap) : Translation.values.spacingRelated

                                QQC2.Label {
                                    textFormat: Text.PlainText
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
                                    target: detail.sample?.id ?? ""
                                    enabled: detail.sample ? detail.sample.enabled : false
                                    editable: true
                                    from: detail.sample && detail.sample.number ? detail.sample.number.low : 0
                                    to: detail.sample && detail.sample.number ? detail.sample.number.high : 0
                                    stepSize: detail.sample && detail.sample.number ? detail.sample.number.step : 1
                                    Accessible.name: detail.sample ? detail.sample.text : ""
                                    Accessible.description: Ui.spoken(detail.sample)
                                    onValueModified: root.number(detail.sample.id, value)
                                    onStepped: (by, typed) => root.step(detail.sample.id, by, typed)
                                    Binding on value {
                                        value: detail.sample && detail.sample.number ? detail.sample.number.value : 0
                                        when: detail.sample !== null && detail.sample.number !== null
                                        restoreMode: Binding.RestoreNone
                                    }
                                }
                            }
                        }

                        // Why a button of the stepper is off.
                        LimitLine {
                            readonly property string nodeId: Ui.part(root.detail, "sample-windows-limit")?.id ?? ""
                            objectName: "layout-sample-value-limit"
                            text: Ui.text(Ui.part(root.detail, "sample-windows-limit"))
                        }

                        // The name of the layout with the tag of where it is in use, what it
                        // does, and the button that puts it in use while it is not.
                        ColumnLayout {
                            readonly property string nodeId: detail.head?.id ?? ""
                            objectName: "layout-detail-head"
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            visible: detail.head !== null
                            spacing: Translation.values.spacingTight

                            // The name, then the tag of where it is in use beside it while both fit; a long name ends in an ellipsis.
                            RowLayout {
                                readonly property string nodeId: Ui.part(detail.head, "heading")?.id ?? ""
                                objectName: "layout-detail-heading"
                                Layout.fillWidth: true
                                Layout.minimumWidth: 0
                                spacing: Translation.values.spacingRelated

                                QQC2.Label {
                                    textFormat: Text.PlainText
                                    readonly property string nodeId: Ui.part(Ui.part(detail.head, "heading"), "title")?.id ?? ""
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
                                    readonly property string nodeId: badge?.id ?? ""
                                    id: useTag
                                    objectName: "layout-detail-badge"
                                    readonly property var badge: Ui.part(Ui.part(detail.head, "heading"), "badge")
                                    visible: badge !== null
                                    text: Ui.text(badge)
                                    tone: root.pictureStroke
                                }

                            }

                            QQC2.Label {
                                textFormat: Text.PlainText
                                readonly property string nodeId: Ui.part(detail.head, "description")?.id ?? ""
                                objectName: "layout-detail-description"
                                Layout.fillWidth: true
                                visible: Ui.part(detail.head, "description") !== null
                                wrapMode: Text.Wrap
                                text: Ui.text(Ui.part(detail.head, "description"))
                                color: Ui.mutedText
                                Accessible.name: text
                            }

                            ActionButton {
                                readonly property string nodeId: node?.id ?? ""
                                objectName: "layout-use"
                                readonly property var useRow: Ui.part(detail.head, "use-row")
                                readonly property var node: useRow ? Ui.part(useRow, "use") : null
                                Layout.alignment: Qt.AlignLeft
                                visible: node !== null
                                primary: node?.prominent === true
                                text: node ? node.text : ""
                                Accessible.name: text
                                onClicked: layouts.press(node.id)
                            }
                        }

                        Kirigami.Separator {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: knobsColumn.top
                            visible: detail.knobs !== null
                        }

                        // The controls of the main pane: the heading, the count as a stepper and
                        // the size as a slider with its value and unit apart. The controls are
                        // direct children of this column so their y is in the same space as the
                        // heading's, which the tests read.
                        Item {
                            readonly property string nodeId: detail.knobs?.id ?? ""
                            id: knobsColumn
                            objectName: "layout-detail-knobs"
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            Layout.maximumWidth: detail.width - detail.leftPadding - detail.rightPadding
                            visible: detail.knobs !== null

                            readonly property var countNode: Ui.parts(detail.knobs, "row").find(n => n.key === "session.main-pane-count") ?? null
                            readonly property var ratioNode: Ui.parts(detail.knobs, "row").find(n => n.key === "session.main-pane-ratio") ?? null

                            QQC2.Label {
                                textFormat: Text.PlainText
                                readonly property string nodeId: Ui.part(detail.knobs, "heading")?.id ?? ""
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
                                    readonly property string nodeId: modelData?.id ?? ""
                                    required property var modelData
                                    readonly property var box: Ui.part(modelData, "control")
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                    spacing: Translation.values.spacingRelated

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                        spacing: Translation.values.spacingTight

                                        QQC2.Label {
                                            textFormat: Text.PlainText
                                            objectName: "layout-knob-session.main-pane-count-label"
                                            Layout.fillWidth: true
                                            Layout.minimumWidth: 0
                                            wrapMode: Text.Wrap
                                            text: modelData.text
                                            Accessible.ignored: true
                                        }

                                        // Why the last number was refused; it exists only while the
                                        // refusal stands.
                                        RowLayout {
                                            readonly property var refusal: Ui.part(modelData, "reason")
                                            readonly property string nodeId: refusal?.id ?? ""
                                            objectName: "layout-knob-session.main-pane-count-error"
                                            Layout.fillWidth: true
                                            Layout.minimumWidth: 0
                                            visible: refusal !== null
                                            spacing: Translation.values.spacingTight
                                            Accessible.role: Accessible.AlertMessage
                                            Accessible.name: Ui.text(refusal)

                                            Kirigami.Icon {
                                                Layout.alignment: Qt.AlignTop
                                                implicitWidth: Translation.iconSmall
                                                implicitHeight: Translation.iconSmall
                                                source: "dialog-error-symbolic"
                                                color: Kirigami.Theme.negativeTextColor // state-color: non-text
                                                isMask: true
                                                Accessible.ignored: true
                                            }
                                            QQC2.Label {
                                                textFormat: Text.PlainText
                                                Layout.fillWidth: true
                                                Layout.minimumWidth: 0
                                                wrapMode: Text.Wrap
                                                font: Kirigami.Theme.smallFont
                                                color: Translation.stateText(Kirigami.Theme.negativeTextColor, Ui.surfaceBackground)
                                                text: Ui.text(parent.refusal)
                                                Accessible.ignored: true
                                            }
                                        }
                                    }

                                    Stepper {
                                        // The node this box draws, read by the peer-frame test.
                                        readonly property string nodeId: target
                                        objectName: "layout-knob-session.main-pane-count"
                                        target: box.id
                                        Layout.alignment: Qt.AlignVCenter
                                        Layout.minimumWidth: 0
                                        Layout.maximumWidth: ShellActions.mainCountWidth(detail.width)
                                        enabled: box.enabled
                                        editable: true
                                        from: box.number ? box.number.low : 0
                                        to: box.number ? box.number.high : 0
                                        stepSize: box.number ? box.number.step : 1
                                        Accessible.name: box.text
                                        Accessible.description: Ui.spoken(box)
                                        onValueModified: root.number(box.id, value)
                                        onStepped: (by, typed) => root.step(box.id, by, typed)
                                        Binding on value {
                                            value: box.number ? box.number.value : 0
                                            when: box.number !== null
                                            restoreMode: Binding.RestoreNone
                                        }
                                    }
                                }
                            }

                            LimitLine {
                                readonly property string nodeId: Ui.part(detail.knobs, "main-pane-count-limit")?.id ?? ""
                                objectName: "layout-knob-session.main-pane-count-limit"
                                text: Ui.text(Ui.part(detail.knobs, "main-pane-count-limit"))
                            }

                            Repeater {
                                model: knobsColumn.ratioNode ? [knobsColumn.ratioNode] : []

                                // Slider line: the label with its value at the
                                // right, then the slider across the whole width of the card.
                                ColumnLayout {
                                    readonly property string nodeId: modelData?.id ?? ""
                                    required property var modelData
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                    spacing: Translation.values.spacingTight

                                    RowLayout {
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                        spacing: Translation.values.spacingRelated

                                        QQC2.Label {
                                            textFormat: Text.PlainText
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
                                            textFormat: Text.PlainText
                                            objectName: "layout-knob-session.main-pane-ratio-unit"
                                            visible: modelData.number !== null
                                            text: modelData.number ? StyleCatalog.ratioReadout(modelData.number.value, Ui.tr("ui-unit-percent")) : ""
                                            Accessible.ignored: true
                                        }
                                    }

                                    RatioSlider {
                                        objectName: "layout-knob-session.main-pane-ratio-slider"
                                        readonly property color markGround: Ui.surfaceBackground
                                        fill: Ui.freeAccent ? Ui.accentMark(markGround) : root.pictureStroke
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                        enabled: modelData.enabled
                                        from: modelData.number ? modelData.number.low : 0
                                        to: modelData.number ? modelData.number.high : 0
                                        stepSize: modelData.number ? modelData.number.step : ShellActions.numberStep()
                                        snapMode: ShellActions.numberSnaps() ? QQC2.Slider.SnapAlways : QQC2.Slider.NoSnap
                                        Accessible.name: modelData.text
                                        // Qt says the value of the handle, which rests at an end for a size past it.
                                        Accessible.description: [modelData.number?.spoken ?? "", Ui.spoken(modelData)].filter(text => text !== "").join(". ")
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
                                textFormat: Text.PlainText
                                readonly property string nodeId: reason?.id ?? ""
                                objectName: "layout-no-main-pane"
                                Layout.fillWidth: true
                                readonly property var reason: Ui.part(detail.knobs, "no-main-pane") ?? Ui.part(detail.knobs, "main-pane-not-in-use")
                                visible: reason !== null
                                wrapMode: Text.Wrap
                                text: Ui.text(reason)
                                font: Kirigami.Theme.smallFont
                                color: Ui.mutedText
                            }

                            // The numbers of the steps, each under its place on the track. The slider says its value.
                            RowLayout {
                                readonly property var steps: Ui.part(detail.knobs, "main-pane-steps")
                                readonly property string nodeId: steps?.id ?? ""
                                objectName: "layout-main-pane-steps"
                                Layout.fillWidth: true
                                spacing: 0
                                Repeater {
                                    model: parent.steps ? Ui.parts(parent.steps, "step") : []
                                    QQC2.Label {
                                        required property var modelData
                                        readonly property string nodeId: modelData.id
                                        objectName: "layout-main-pane-step-" + modelData.key
                                        // Parts that fill the row are equally wide, whatever their text.
                                        Layout.fillWidth: modelData.fill
                                        Layout.preferredWidth: modelData.fill ? 1 : implicitWidth
                                        textFormat: Text.PlainText
                                        text: modelData.text
                                        readonly property int weight: Ui.weight(modelData)
                                        font.family: Kirigami.Theme.smallFont.family
                                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                                        font.weight: weight
                                        color: Ui.ink(modelData)
                                        Accessible.ignored: true
                                    }
                                }
                            }

                            // The settings of the main pane that are not of the layout shown (the
                            // resize step), as the core puts them at the end of the controls.
                            ColumnLayout {
                                readonly property string nodeId: Ui.part(detail.knobs, "step")?.id ?? ""
                                visible: nodeId !== ""
                                Repeater {
                                    model: Ui.parts(Ui.part(detail.knobs, "step"), "row")

                                    NumberRow {
                                        id: stepRow

                                        required property var modelData
                                        readonly property var control: Ui.part(modelData, "control")
                                        readonly property var number: control ? control.number : null
                                        readonly property var refusal: Ui.part(modelData, "error")
                                        readonly property string nodeId: modelData.id
                                        controlNodeId: control?.id ?? ""
                                        descriptionNodeId: Ui.part(modelData, "description")?.id ?? ""
                                        unitNodeId: Ui.part(modelData, "unit")?.id ?? ""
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
                        }

                        Kirigami.Separator {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: detailActions.top
                            visible: detail.actions !== null
                        }

                        // The menu that moves the layout shown in the cycle, then the button that
                        // takes it out.
                        Item {
                            id: detailActions
                            readonly property string nodeId: detail.actions?.id ?? ""
                            objectName: "layout-detail-actions"
                            Layout.fillWidth: true
                            visible: detail.actions !== null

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
                                        spacing: Translation.values.spacingTight

                                        Kirigami.Icon {
                                            objectName: parent.parent.objectName + "-icon"
                                            source: root.iconFor(modelData.symbol ?? "")
                                            isMask: true
                                            color: enabled ? Kirigami.Theme.textColor : Kirigami.Theme.disabledTextColor
                                            implicitWidth: Translation.iconSmall
                                            implicitHeight: Translation.iconSmall
                                        }

                                        QQC2.Label {
                                            textFormat: Text.PlainText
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
                            RowLayout {
                                readonly property string nodeId: Ui.part(detail.actions, "tools")?.id ?? ""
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
                                        onActivated: index => layouts.choose(nodeId, index)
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
            textFormat: Text.PlainText
            readonly property string nodeId: root.galleryError?.id ?? ""
            objectName: "layouts-gallery-error"
            Layout.fillWidth: true
            visible: root.galleryError !== null
            wrapMode: Text.Wrap
            color: Translation.stateText(Kirigami.Theme.negativeTextColor)
            text: Ui.text(root.galleryError)
            Accessible.role: Accessible.AlertMessage
            Accessible.name: text
        }

        // "Where to use": the switches, then the table of the areas and the monitors.
        WhereToUse {
            dark: root.dark
            where: root.where
            table: root.table
            head: root.head
            compact: root.compact
            controller: layouts
        }

        // The model owns editing and row order. Give its delegates the containers of
        // their nodes.
        Instantiator {
            id: rowList
            objectName: "layouts-rows"
            model: root.rowsModel
            delegate: RowDelegate {
                page: root.page
                rowsModel: root.rowsModel
                formRows: true
                folds: root.folds
                onFoldPressed: id => root.press(id)
            }
            function itemAtIndex(index) { return objectAt(index); }
            function attach() {
                const groups = [];
                for (const repeater of [initialGroups, behaviorGroups]) {
                    for (let i = 0; i < repeater.count; ++i)
                        groups.push(repeater.itemAt(i));
                }
                for (let i = 0; i < count; ++i) {
                    const item = objectAt(i);
                    if (!item)
                        continue;
                    const group = groups.find(g => g?.nodeId && (item.rowNodeId === g.nodeId || item.rowNodeId?.startsWith(g.nodeId + "/")));
                    const host = group ? group.hostFor(item.rowNodeId) : extraRows;
                    if (item.parent !== host) {
                        item.parent = host;
                        item.width = Qt.binding(() => host.width);
                    }
                }
            }
            onObjectAdded: Qt.callLater(attach)
        }
        Connections {
            target: root
            function onPageChanged() { Qt.callLater(rowList.attach); }
        }

        Repeater {
            id: initialGroups
            model: Ui.parts(root.page, "group")
            LayoutRows {}
        }
        Column {
            id: extraRows
            Layout.fillWidth: true
            visible: children.length > 0
        }

        Item {
            readonly property string nodeId: root.behavior?.id ?? ""
            Layout.fillWidth: true
            visible: root.behavior !== null
            // The heading over the folds of the section's behavior.
            GroupHeading {
                readonly property string nodeId: Ui.part(root.behavior, "heading")?.id ?? ""
                objectName: "layouts-behavior"
                Layout.fillWidth: true
                visible: root.behavior !== null
                title: Ui.text(Ui.part(root.behavior, "heading"))
            }

            Item {
                readonly property string nodeId: root.behaviorCard?.id ?? ""
                Layout.fillWidth: true
                Repeater {
                    id: behaviorGroups
                    model: Ui.parts(root.behaviorCard, "group")
                    LayoutRows { block: initialGroups.count + index }
                }
                Item {
                    readonly property string nodeId: root.customFold?.id ?? ""
                    Layout.fillWidth: true
                    visible: root.customFold !== null

                    // The folder of the reader's own layouts, the third group of "Behavior": a plain group
                    // of the tree under its heading; the button sends the press the GTK button sends.
                    GroupHeading {
                        readonly property string nodeId: Ui.part(root.customFold, "heading")?.id ?? ""
                        objectName: "layouts-custom-heading"
                        Layout.fillWidth: true
                        visible: root.customFold !== null
                        title: Ui.text(Ui.part(root.customFold, "heading"))
                    }

                    FormListCard {
                        readonly property string nodeId: Ui.part(root.customFold, "card")?.id ?? ""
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
                                readonly property string nodeId: modelData.id
                                controlNodeId: (Ui.part(modelData, "error") ?? statusNode)?.id ?? ""
                                Layout.fillWidth: true
                                formRow: true
                                enabled: modelData.enabled
                                text: Ui.text(modelData)
                                body: Ui.text(Ui.part(modelData, "error")) || Ui.text(statusNode)
                                // The valid status draws the core's tag pill; an error keeps the muted label.
                                tagPill: statusNode?.tag?.brand ? statusNode.tag : null
                                Accessible.name: text
                                Accessible.description: body
                            }
                        }

                        ButtonRow {
                            readonly property string nodeId: folderRow?.id ?? ""
                            controlNodeId: folderButton?.id ?? ""
                            descriptionNodeId: Ui.part(folderRow, "description")?.id ?? ""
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
                            readonly property string nodeId: cli?.id ?? ""
                            descriptionNodeId: Ui.part(cli, "description")?.id ?? ""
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
                                spacing: Translation.values.spacingTight

                                Rectangle {
                                    readonly property string nodeId: Ui.part(cliRow.cli, "tabs")?.id ?? ""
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
                                                readonly property string nodeId: modelData?.id ?? ""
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
                                                onClicked: {
                                                    checked = Qt.binding(() => modelData.checked === true);
                                                    root.press(modelData.id);
                                                }
                                            }
                                        }
                                    }
                                }

                                RowLayout {
                                    readonly property string nodeId: Ui.part(cliRow.cli, "row")?.id ?? ""
                                    Layout.fillWidth: true
                                    spacing: Translation.values.spacingTight

                                    QQC2.TextField {
                                        readonly property string nodeId: cliRow.command?.id ?? ""
                                        objectName: "layouts-cli-command"
                                        Layout.fillWidth: true
                                        readOnly: true
                                        selectByMouse: true
                                        text: Ui.text(cliRow.command)
                                        font: Translation.fontFixedWidth
                                        Accessible.name: text
                                    }

                                    QQC2.Button {
                                        readonly property string nodeId: cliRow.copy?.id ?? ""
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
                            readonly property string nodeId: Ui.part(root.customFold, "error")?.id ?? ""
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
        }

    }
}
