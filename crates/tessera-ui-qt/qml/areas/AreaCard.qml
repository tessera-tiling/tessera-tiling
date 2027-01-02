// SPDX-License-Identifier: GPL-3.0-or-later
// AreaCard.qml
// One card of the board: the miniature of the area, its name, what it says and the layout it
// uses. The node of the card, the values the page drew the cards with and the scheme the
// window is in are the ones the page hands over; the press and the drop go back to the page.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.ItemDelegate {
    readonly property string nodeId: modelData?.id ?? ""
    id: card

    required property var modelData
    // The values the page drew the cards with, the scheme the window is in and the controller
    // that carries what the reader did back.
    required property var drawn
    required property var scheme
    required property var controller
    // The row the reader is dragging, "" while none is.
    required property string dragRow

    // The card was pressed.
    signal cardPressed(string id)
    // The dragged row was dropped on the card.
    signal dropped(string row, string key)

    readonly property var head: part(modelData, "head")
    readonly property var here: part(head, "here")
    readonly property var caption: part(modelData, "caption")
    readonly property var thumbnail: part(modelData, "thumbnail")
    readonly property var layoutChoice: part(modelData, "layout")

    objectName: "areas-card-" + modelData.key
    Layout.fillWidth: true
    Layout.preferredWidth: Translation.values.measureAreaCardMinWidth
    // The cards of a row stand as tall as the tallest of them (`.board` grid, `align-items: stretch`).
    Layout.fillHeight: true
    // The card is drawn with the values of the realization: the chosen one with
    // the accent outline, not filled. The button is not checkable, so a click
    // never flips it ahead of the page's own answer.
    focusPolicy: Qt.StrongFocus
    checked: modelData.checked
    leftPadding: card.drawn && card.drawn.areas ? card.drawn.areas.cardPadding : 0
    rightPadding: card.drawn && card.drawn.areas ? card.drawn.areas.cardPadding : 0
    topPadding: card.drawn && card.drawn.areas ? card.drawn.areas.cardPadding : 0
    bottomPadding: card.drawn && card.drawn.areas ? card.drawn.areas.cardPadding : 0
    Accessible.name: Ui.text(modelData)
    onClicked: card.cardPressed(modelData.id)

    // The child of `node` the tree calls `name`, `null` when it has none.
    function part(node, name) {
        return node ? (node.children.find(child => child.name === name) ?? null) : null;
    }

    // one card node, drawn with the card values of tessera-ui.
    background: Rectangle {
        readonly property bool activeOutline: card.checked || drop.containsDrag || card.activeFocus || card.visualFocus
        radius: Translation.values.measureCardRadius
        color: Ui.surfaceBackground
        // The card takes the live theme surface and ink; the pane chooses the roles.
        border.width: activeOutline ? (card.drawn && card.drawn.areas ? card.drawn.areas.selectedBorderWidth : Translation.values.measureCardBorder) : (card.drawn ? card.drawn.card.borderWidth : Translation.values.measureCardBorder)
        border.color: activeOutline ? Kirigami.Theme.highlightColor : Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutlineMid)
    }
    DropArea {
        id: drop
        objectName: "areas-card-drop-" + card.modelData.key
        anchors.fill: parent
        onDropped: card.dropped(card.dragRow, card.modelData.key)
    }
    contentItem: ColumnLayout {
        Kirigami.Theme.colorSet: Kirigami.Theme.View
        spacing: Ui.space(card.modelData.gap)
        Canvas {
            readonly property string nodeId: card.part(card.modelData, "thumbnail")?.id ?? ""
            id: canvas
            objectName: "areas-card-preview-" + card.modelData.key
            Layout.fillWidth: true
            // The canvas is the screen plus the padding the core names on every side.
            readonly property real pad: card.drawn.canvasPadding ?? 0
            // The picture keeps the shape the core gives it, as tall as its area and in its middle.
            readonly property real aspect: card.thumbnail && card.thumbnail.miniature ? card.thumbnail.miniature.pictureAspect ?? 0 : 0
            readonly property real pictureWidth: aspect > 0 ? Math.min(width, height / aspect) : width
            readonly property real pictureLeft: (width - pictureWidth) / 2
            implicitHeight: card.drawn && card.drawn.areas ? width * card.drawn.areas.thumbnailAspect : 0
            Accessible.ignored: true
            readonly property color cell: card.scheme?.miniature?.outline ?? "transparent"
            onWidthChanged: requestPaint()
            onHeightChanged: requestPaint()
            Connections {
                target: card
                function onModelDataChanged() { canvas.requestPaint(); }
                function onSchemeChanged() { canvas.requestPaint(); }
            }
            onPaint: {
                const ctx = getContext("2d");
                ctx.reset();
                const miniature = card.thumbnail ? card.thumbnail.miniature : null;
                if (!miniature || !card.scheme) {
                    return;
                }
                ctx.translate(pictureLeft, 0);
                const kx = pictureWidth / (card.drawn.area[0] + 2 * pad);
                const ky = height / (card.drawn.area[1] + 2 * pad);
                const k = Math.min(kx, ky);
                const r = (card.drawn.windowRadius ?? card.drawn.card.radius) * k;
                const size = Math.round(Translation.measureAreaGlyphSize);
                const centre = piece => ctx.fillText(piece.letter, (pad + piece.rect[0] + piece.rect[2] / 2) * kx, (pad + piece.rect[1] + piece.rect[3] / 2) * ky + size * card.drawn.glyphBaseline);
                const frame = piece => [(pad + piece.rect[0]) * kx, (pad + piece.rect[1]) * ky, piece.rect[2] * kx, piece.rect[3] * ky];
                const tile = piece => {
                    ctx.fillStyle = card.scheme.miniature[piece.tone].fill;
                    ctx.beginPath();
                    ctx.roundedRect(...frame(piece), r, r);
                    ctx.fill();
                    ctx.stroke();
                };
                const letter = piece => {
                    ctx.fillStyle = card.scheme.miniature[piece.tone].letter;
                    centre(piece);
                };
                // The grey canvas the windows lie on.
                ctx.fillStyle = Qt.alpha(Ui.textColor, card.drawn.canvasOpacity).toString();
                ctx.beginPath();
                ctx.roundedRect(0, 0, pictureWidth, height, (card.drawn.canvasRadius ?? 0) * k, (card.drawn.canvasRadius ?? 0) * k);
                ctx.fill();
                ctx.font = card.drawn.glyphWeight + " " + size + "px sans-serif";
                ctx.textAlign = "center";
                ctx.textBaseline = "alphabetic";
                ctx.lineWidth = card.drawn.stroke;
                ctx.strokeStyle = cell;
                const floatingTile = piece => {
                    // A floating piece is opaque, rounded and shadowed (`.lv i.float`): it
                    // covers the tiled letter under it, corners and all. The shadow is the
                    // thumbnail's (DrawnValues): its layers, offset, growth, alpha and colour.
                    const [x, y, w, h] = frame(piece);
                    for (let layer = 0; layer < card.drawn.shadowLayers; ++layer) {
                        const grow = layer * card.drawn.shadowGrowth;
                        ctx.globalAlpha = card.drawn.shadowAlpha;
                        ctx.fillStyle = card.drawn.shadowColor;
                        ctx.beginPath();
                        ctx.roundedRect(x - grow, y + card.drawn.shadowOffset - grow, w + 2 * grow, h + 2 * grow, r + grow, r + grow);
                        ctx.fill();
                    }
                    ctx.globalAlpha = 1;
                    ctx.fillStyle = card.background.color;
                    ctx.beginPath();
                    ctx.roundedRect(...frame(piece), r, r);
                    ctx.fill();
                    ctx.strokeStyle = cell;
                    ctx.stroke();
                    ctx.fillStyle = cell;
                    centre(piece);
                };
                for (const pass of card.drawn.paintPasses) {
                    switch (pass) {
                    case "tiledBodies": miniature.tiled.forEach(tile); break;
                    case "tiledLetters": miniature.tiled.forEach(letter); break;
                    case "floating":
                        ctx.setLineDash(card.drawn.dash);
                        miniature.floating.forEach(floatingTile);
                        break;
                    }
                }
            }

            // The count of the windows the layout covers lies over the picture, as far from its
            // lower right corner as the core says.
            HiddenBadge {
                objectName: "areas-card-badge-" + card.modelData.key
                badge: card.thumbnail && card.thumbnail.miniature ? card.thumbnail.miniature.badge : null
                palette: card.scheme ? card.scheme.palette : null
                x: badge ? canvas.pictureLeft + canvas.pictureWidth - badge.right - width : 0
                y: badge ? canvas.height - badge.bottom - height : 0
            }
        }
        RowLayout {
            readonly property string nodeId: card.head?.id ?? ""
            objectName: "areas-card-head-" + card.modelData.key
            Layout.fillWidth: true
            // As tall with the mark as without it: the cards of a row keep their lines level.
            Layout.preferredHeight: Math.max(Ui.groupTitleLine, headMark.implicitHeight)
            spacing: card.drawn && card.drawn.areas ? card.drawn.areas.cardGap : Ui.space(card.head.gap)
            // The gap over the name and over the choice is the one the solver leaves.
            Layout.topMargin: Ui.space(card.head?.lead)
            QQC2.Label {
                textFormat: Text.PlainText
                id: headName
                objectName: "areas-card-name-" + card.modelData.key
                Layout.fillWidth: true
                // The name stays on its line; the card speaks it whole.
                elide: Text.ElideRight
                font.pointSize: Translation.fontPointSizeBody
                font.weight: Ui.weight(card.head)
                lineHeightMode: Text.FixedHeight
                lineHeight: Ui.groupTitleLine
                color: Ui.textColor
                text: Ui.text(card.head)
                Accessible.ignored: true
            }
            Pill {
                readonly property string nodeId: card.here?.id ?? ""
                id: headMark
                objectName: "areas-card-here-" + card.modelData.key
                visible: card.here !== null
                tone: card.scheme ? card.scheme.window.stroke : Ui.accentColor
                maximumRadius: card.drawn.hereRadius
                weight: Translation.values.weightHereTag
                text: Ui.text(card.here)
            }
        }
        QQC2.Label {
            textFormat: Text.PlainText
            readonly property string nodeId: card.caption?.id ?? ""
            objectName: "areas-card-caption-" + card.modelData.key
            Layout.fillWidth: true
            // The caption takes what a taller card of the row leaves: the selectors stand level.
            Layout.fillHeight: true
            verticalAlignment: Text.AlignTop
            visible: card.caption !== null
            wrapMode: Text.Wrap
            text: Ui.text(card.caption)
            font: Kirigami.Theme.smallFont
            color: Ui.mutedText
            Accessible.ignored: true
        }
        ChoiceBox {
            readonly property string nodeId: card.layoutChoice?.id ?? ""
            id: layoutBox
            objectName: "areas-card-layout-" + card.modelData.key
            font.pointSize: Translation.fontPointSizeBody
            background: Rectangle {
                implicitWidth: Translation.measureFieldWidth
                implicitHeight: Translation.values.measureControlHeight
                radius: Translation.measureControlRadius
                color: Ui.surfaceBackground
                border.width: Translation.values.measureCardBorder
                border.color: layoutBox.activeFocus || layoutBox.pressed ? Kirigami.Theme.highlightColor : Ui.borderColor
            }
            Layout.fillWidth: true
            Layout.topMargin: Ui.space(card.layoutChoice?.lead)
            visible: card.layoutChoice !== null
            Accessible.name: card.layoutChoice ? card.layoutChoice.text : ""
            model: card.layoutChoice ? card.layoutChoice.options.map(option => option.text) : []
            selected: card.layoutChoice ? (card.layoutChoice.selected ?? -1) : -1
            onActivated: index => card.controller.choose(card.layoutChoice.id, index)
        }
    }
}
