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
    // Whether the card has the mark of Tessera: on the corner of the thumbnail, or at the left of
    // the lines when it draws none.
    property bool mark: false
    // The sign before the title of a warning or a failure, as the calls of the core that paint it
    // (`Ui.replay`); empty draws none.
    property string sign: ""
    // Where the core puts them for the lines Qt laid out.
    property bool markAtTop: false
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
    // What the parts are named after: "thumbnail", "thumbnailMark", "mark", "lines", "message",
    // "sign" and "detail" behind it.
    property string namePrefix: ""

    property real borderWidth
    property color borderColor
    property real cardRadius
    property real paddingTop
    property real paddingRight
    property real paddingBottom
    property real paddingLeft
    property real spacing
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
    property real markSize
    property real thumbnailMarkSize
    property real thumbnailMarkOffset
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

    // The icon of the application in its own colours. A screen reader hears the name in the text.
    component Mark: Image {
        height: width
        source: "qrc:/icons/hicolor/scalable/apps/app.tesseratiling.Tessera.svg"
        sourceSize: Qt.size(width, height)
        Accessible.ignored: true
    }

    // Text and positioners lay out on the next polish; the window is sized by `width` at once.
    function layoutNow() {
        titleText.forceLayout();
        detailText.forceLayout();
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
            readonly property var paintInputs: [frames, card.thumbnailBackground, card.mainTile,
                                                card.tileFill, card.tileBorder, card.tileBorderWidth]
            onPaintInputsChanged: requestPaint()
            onPaint: {
                const ctx = getContext("2d");
                ctx.reset();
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

            Mark {
                objectName: card.namePrefix + "thumbnailMark"
                visible: card.mark
                x: -card.thumbnailMarkOffset
                y: -card.thumbnailMarkOffset
                width: card.thumbnailMarkSize
            }
        }

        Mark {
            objectName: card.namePrefix + "mark"
            visible: card.mark && card.frames === ""
            y: card.markAtTop ? 0 : Math.round((row.height - height) / 2)
            width: card.markSize
        }

        Column {
            id: lines

            objectName: card.namePrefix + "lines"
            anchors.verticalCenter: parent.verticalCenter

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
            Column {
                id: actions
                objectName: card.namePrefix + "actions"
                Repeater {
                    id: buttonList
                    // Primary and secondary keep their delegates when only text changes.
                    model: card.labels.length
                    Controls.Button {
                        required property int index
                        objectName: card.namePrefix + "hudButton" + index
                        text: card.labels[index] ?? ""
                        Accessible.name: text
                        width: Math.max(implicitWidth, Translation.values.measureMinTarget)
                        height: Math.max(implicitHeight, Translation.values.measureMinTarget)
                        focusPolicy: Qt.NoFocus
                        onClicked: card.activated(index)
                    }
                }
            }
        }
    }
}
