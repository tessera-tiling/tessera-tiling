// SPDX-License-Identifier: GPL-3.0-or-later
// The HUD card: the layout drawn as tiles beside its name in bold and a smaller second line, on a
// translucent shadowed card as wide as what it holds. `HudWindow.qml` shows it in the HUD
// window; the Application page draws it as the preview of the notice. Every measure and colour
// is a property set from the card the core declares (`DrawnValues.hud`); this file holds none of
// its own.
import QtQuick
import QtQuick.Controls as Controls
import org.kde.kirigami as Kirigami

Kirigami.ShadowedRectangle {
    id: card
    property var labels: []
    signal activated(int index)
    property alias buttons: buttonList

    // The line the card shows, in bold.
    property string message: ""
    // The smaller line under it; empty shows none.
    property string detail: ""
    // The whole announcement on one line, what a screen reader hears; empty means `message`.
    property string summary: ""
    // The layout of the notice as a JSON array of `{x, y, w, h, main, float}` in the card's
    // own pixels; empty draws none.
    property string frames: ""
    property var artwork: null
    property var comparison: null
    property int comparisonTick: 0
    readonly property int comparisonIndex: !comparison || comparison.count === 0 || comparisonTick >= comparison.count * 2 ? (comparison?.count ?? 0) : comparisonTick % comparison.count
    onComparisonChanged: comparisonTick = 0
    Timer {
        interval: card.comparison ? Math.max(1, card.comparison.frameMs) : 1
        repeat: true
        running: card.visible && card.comparison && card.comparison.count > 0 && card.comparisonTick < card.comparison.count * 2
        onTriggered: card.comparisonTick++
    }
    // Where the card model places the image (`CardBadge.qml`).
    property string badge: ""
    // The sign before the title of a warning or a failure, as the calls of the core that paint it
    // (`Ui.replay`); empty draws none.
    property string sign: ""
    // Where the core puts it for the lines Qt laid out.
    property real signTop: 0
    // Whether a screen reader hears the card as an alert (the HUD does, a preview does not).
    property bool announces: true
    // What the core fits the card to (`hud.rs`): the widest a line of text may be, then the
    // card's own size. `fitted` means the core returned a rectangle; otherwise, the card uses
    // what it holds.
    property real textRoom: -1
    property bool fitted: false
    property real fittedWidth: 0
    property real fittedHeight: 0
    // The part names: "thumbnail", "badge", "lines", "message", "sign" and "detail".
    property string namePrefix: ""

    property real borderWidth
    property color borderColor
    property real cardRadius
    property real paddingTop
    property real paddingRight
    property real paddingBottom
    property real paddingLeft
    property real spacing
    // The gap between the stacked lines and the buttons under them, as the core names it.
    property real lineGap
    property color background
    property real shadowOffsetY
    property real shadowBlur
    property color shadowColor
    property color titleColor
    property real titleSize
    property int titleWeight: Font.Normal
    property color detailColor
    property real detailSize
    property int detailWeight: Font.Normal
    property real thumbnailWidth
    property real thumbnailHeight
    property real thumbnailRadius
    property color thumbnailBackground
    // The clear room a window keeps on each side of the card, for its shadow and its badge.
    property real room
    property real signSize
    property real signGap
    property color tileBorder
    property real tileBorderWidth
    property real tileRadius
    // Dash and gap of the outline of a floating window.
    property real tileDash
    property real tileDashGap
    property color tileFill
    property color mainTile
    property real buttonHeight
    property real buttonPadding
    property real buttonRadius
    property color buttonFill
    property color buttonHover
    property color buttonText
    property real buttonTextSize
    property int buttonTextWeight: Font.Normal

    // Text and positioners lay out on the next polish; the window is sized by `width` at once.
    function layoutNow() {
        titleText.forceLayout();
        detailText.forceLayout();
        comparisonRow.forceLayout();
        actions.forceLayout();
        lines.forceLayout();
        row.forceLayout();
    }

    width: fitted ? fittedWidth : paddingLeft + row.implicitWidth + paddingRight
    height: fitted ? fittedHeight : paddingTop + row.implicitHeight + paddingBottom
    radius: cardRadius
    color: background
    border.width: borderWidth
    border.color: borderColor
    shadow.size: shadowBlur
    shadow.yOffset: shadowOffsetY
    shadow.color: shadowColor

    Row {
        id: row

        x: card.paddingLeft
        y: card.paddingTop
        spacing: card.spacing

        // The layout drawn as its windows, the main one filled; absent without a layout.
        Canvas {
            id: thumbnail

            objectName: card.namePrefix + "thumbnail"
            readonly property string frames: card.frames

            visible: frames !== ""
            width: card.thumbnailWidth
            height: card.thumbnailHeight
            anchors.verticalCenter: parent.verticalCenter
            // Decorative: the name beside it already says which layout.
            Accessible.ignored: true
            Image {
                id: thumbnailArt
                objectName: card.namePrefix + "thumbnail-artwork"
                anchors.fill: parent
                visible: card.artwork !== null
                readonly property var track: card.artwork?.dark ?? null
                property int frameIndex: 0
                readonly property bool settled: !track || Translation.lessMotion || frameIndex >= track.frames.length
                onTrackChanged: frameIndex = 0
                retainWhileLoading: true
                fillMode: Image.PreserveAspectFit
                sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
                sourceSize.height: Math.ceil(height * Screen.devicePixelRatio)
                source: !track ? "" : Translation.lessMotion || frameIndex >= track.frames.length
                    ? track.still : track.frames[frameIndex]
                Accessible.ignored: true
                Timer {
                    interval: card.artwork ? Math.max(1, card.artwork.frameMs) : 1
                    repeat: true
                    running: thumbnail.visible && !Translation.lessMotion && thumbnailArt.track && thumbnailArt.frameIndex < thumbnailArt.track.frames.length
                    onTriggered: thumbnailArt.frameIndex = card.artwork.loopMs > 0
                        ? (thumbnailArt.frameIndex + 1) % Math.min(thumbnailArt.track.frames.length, Math.ceil(card.artwork.loopMs / Math.max(1, card.artwork.frameMs))) : thumbnailArt.frameIndex + 1
                }
            }
            readonly property var paintInputs: [frames, card.thumbnailBackground, card.mainTile,
                                                card.tileFill, card.tileBorder, card.tileBorderWidth]
            onPaintInputsChanged: requestPaint()
            Connections { target: card; function onArtworkChanged() { thumbnail.requestPaint() } }
            onPaint: {
                const ctx = getContext("2d");
                ctx.reset();
                if (card.artwork !== null) return;
                if (frames === "") {
                    return;
                }
                ctx.fillStyle = card.thumbnailBackground;
                ctx.beginPath();
                ctx.roundedRect(0, 0, width, height, card.thumbnailRadius, card.thumbnailRadius);
                ctx.fill();
                const inset = card.tileBorderWidth / 2;
                ctx.lineWidth = card.tileBorderWidth;
                ctx.strokeStyle = card.tileBorder;
                for (const f of JSON.parse(frames)) {
                    ctx.setLineDash(f.float ? [card.tileDash, card.tileDashGap] : []);
                    ctx.fillStyle = f.main ? card.mainTile : card.tileFill;
                    ctx.beginPath();
                    ctx.roundedRect(f.x + inset, f.y + inset, f.w - 2 * inset,
                                    f.h - 2 * inset, card.tileRadius, card.tileRadius);
                    ctx.fill();
                    if (card.tileBorderWidth > 0) {
                        ctx.stroke();
                    }
                }
            }
        }

        Column {
            id: lines

            objectName: card.namePrefix + "lines"
            anchors.verticalCenter: parent.verticalCenter
            spacing: card.lineGap

            Text {
                id: titleText

                // The room the sign takes before the first word; the next lines start at the edge.
                readonly property real signRoom: card.sign !== "" ? card.signSize + card.signGap : 0
                // Where the first line ends, the room of the sign with it, and how high it is.
                property real firstLineEnd: 0
                property real firstLineHeight: 0

                objectName: card.namePrefix + "message"
                text: card.message
                textFormat: Text.PlainText
                wrapMode: card.textRoom >= 0 ? Text.Wrap : Text.NoWrap
                width: card.textRoom >= 0 ? card.textRoom : implicitWidth + signRoom
                color: card.titleColor
                font.pixelSize: card.titleSize
                font.weight: card.titleWeight
                Accessible.ignored: !card.announces
                Accessible.role: Accessible.AlertMessage
                Accessible.name: card.summary !== "" ? card.summary : card.message
                onLineLaidOut: line => {
                    if (line.number === 0) {
                        line.x = signRoom;
                        line.width -= signRoom;
                        firstLineEnd = signRoom + line.implicitWidth;
                        firstLineHeight = line.height;
                    }
                }

                Canvas {
                    id: signArea

                    objectName: card.namePrefix + "sign"
                    readonly property string ops: card.sign

                    visible: ops !== ""
                    y: Math.round(card.signTop)
                    width: card.signSize
                    height: card.signSize
                    // Decorative: the text a screen reader hears names the level.
                    Accessible.ignored: true
                    onOpsChanged: requestPaint()
                    onPaint: {
                        const ctx = getContext("2d");
                        ctx.reset();
                        if (ops !== "") {
                            Ui.replay(ctx, JSON.parse(ops));
                        }
                    }
                }
            }

            Text {
                id: detailText

                objectName: card.namePrefix + "detail"
                visible: text !== ""
                text: card.detail
                textFormat: Text.PlainText
                wrapMode: card.textRoom >= 0 ? Text.Wrap : Text.NoWrap
                width: card.textRoom >= 0 ? card.textRoom : implicitWidth
                color: card.detailColor
                font.pixelSize: card.detailSize
                font.weight: card.detailWeight
                // The alert above already says the whole line.
                Accessible.ignored: true
            }
            Row {
                id: comparisonRow
                objectName: card.namePrefix + "comparison-row"
                visible: card.comparison !== null
                layoutDirection: card.comparison?.rtl ? Qt.RightToLeft : Qt.LeftToRight
                width: Math.max(0, card.textRoom)
                spacing: card.comparison?.gap ?? 0
                Column {
                    objectName: card.namePrefix + "comparison-now-column"
                    width: Math.max(0, (comparisonRow.width - (card.comparison?.arrowWidth ?? 0) - 2 * comparisonRow.spacing) / 2)
                    Image {
                        objectName: card.namePrefix + "comparison-now"
                        readonly property bool imageReady: status === Image.Ready
                        cache: false
                        width: parent.width
                        height: width * (card.comparison?.aspect ?? 0)
                        source: card.comparison ? "image://tessera-swap/" + card.comparison.id + "/" + card.comparisonIndex + "/0" : ""
                        fillMode: Image.PreserveAspectFit
                        Accessible.name: card.comparison?.nowName ?? ""
                    }
                    Text { text: card.comparison?.nowCaption ?? ""; color: card.detailColor }
                    Text { text: card.comparison?.nowName ?? ""; color: card.titleColor; width: parent.width; elide: Text.ElideRight }
                }
                Text { objectName: card.namePrefix + "comparison-arrow"; width: card.comparison?.arrowWidth ?? 0; text: card.comparison?.arrow ?? ""; color: card.detailColor; horizontalAlignment: Text.AlignHCenter; Accessible.ignored: true }
                Column {
                    objectName: card.namePrefix + "comparison-suggested-column"
                    width: Math.max(0, (comparisonRow.width - (card.comparison?.arrowWidth ?? 0) - 2 * comparisonRow.spacing) / 2)
                    Image {
                        objectName: card.namePrefix + "comparison-suggested"
                        readonly property bool imageReady: status === Image.Ready
                        cache: false
                        width: parent.width
                        height: width * (card.comparison?.aspect ?? 0)
                        source: card.comparison ? "image://tessera-swap/" + card.comparison.id + "/" + card.comparisonIndex + "/1" : ""
                        fillMode: Image.PreserveAspectFit
                        Accessible.name: card.comparison?.suggestedName ?? ""
                    }
                    Text { text: card.comparison?.suggestedCaption ?? ""; color: card.detailColor }
                    Text { text: card.comparison?.suggestedName ?? ""; color: card.titleColor; width: parent.width; elide: Text.ElideRight }
                }
            }
            Column {
                id: actions
                objectName: card.namePrefix + "actions"
                // Without a button the tree names no gap where one would stand.
                visible: card.labels.length > 0
                spacing: card.lineGap
                Repeater {
                    id: buttonList
                    // Primary and secondary keep their delegates when only text changes.
                    model: card.labels.length
                    Controls.Button {
                        id: action
                        required property int index
                        objectName: card.namePrefix + "hudButton" + index
                        text: card.labels[index] ?? ""
                        Accessible.name: text
                        leftPadding: card.buttonPadding
                        rightPadding: card.buttonPadding
                        topPadding: 0
                        bottomPadding: 0
                        // `hud.rs` sets the width the core gives for the label.
                        height: card.buttonHeight
                        hoverEnabled: true
                        // The card is dark in both schemes, a native button follows the scheme.
                        contentItem: Text {
                            objectName: action.objectName + "Label"
                            text: action.text
                            textFormat: Text.PlainText
                            color: card.buttonText
                            font.pixelSize: card.buttonTextSize
                            font.weight: card.buttonTextWeight
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                            Accessible.ignored: true
                        }
                        background: Rectangle {
                            objectName: action.objectName + "Ground"
                            radius: card.buttonRadius
                            color: action.hovered || action.down ? card.buttonHover : card.buttonFill
                            border.width: card.borderWidth
                            border.color: card.borderColor
                        }
                        focusPolicy: Qt.NoFocus
                        onClicked: card.activated(index)
                    }
                }
            }
        }
    }

    CardBadge {
        objectName: card.namePrefix + "badge"
        badge: card.badge
    }
}
