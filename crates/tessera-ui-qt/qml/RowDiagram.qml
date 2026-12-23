// SPDX-License-Identifier: GPL-3.0-or-later
// The picture beside a Mouse switch: what the option does, drawn as two windows and one
// gesture. The model hands over what the core painted (`src/diagram.rs`): the strokes, the tint
// of the drop zone, the solid pointer and the resize handle, in pixels of the picture and in the
// colour of each scheme, as calls to replay; the strokes have round caps and joins, as the other
// providers draw them. The QML computes none of them. Screen readers get the sentence of the
// catalog in place of the picture.

import QtQuick
import QtQuick.Controls as QQC2

Canvas {
    id: diagram

    // The JSON of the picture: the grid, the strokes and the shapes; empty for a switch
    // without a picture.
    required property string shapes
    // The catalog sentence that says what the picture shows, in the language of the window.
    required property string description

    // What the core painted: the size of the picture and the calls of each scheme.
    readonly property var model: shapes !== "" ? JSON.parse(shapes) : null
    readonly property real gridWidth: model ? model.width : 0
    readonly property real gridHeight: model ? model.height : 0
    // Whether the window draws a dark theme: the picture takes the calls of that scheme.
    readonly property bool dark: !!(QQC2.ApplicationWindow.window && QQC2.ApplicationWindow.window.dark)

    objectName: "diagram"
    // The compact window has no room for the picture: it is gone, with its space.
    readonly property bool compact: Ui.compact
    // The delegate that holds this item as its `trailing` one decides its visibility, so a
    // switch without a picture is told by its size: none.
    readonly property bool drawn: model !== null && !compact
    visible: drawn
    implicitWidth: drawn ? gridWidth : 0
    implicitHeight: drawn ? gridHeight : 0
    width: implicitWidth
    height: implicitHeight

    Accessible.role: Accessible.Graphic
    Accessible.name: description
    Accessible.ignored: !drawn

    onShapesChanged: requestPaint()
    onModelChanged: requestPaint()
    onDarkChanged: requestPaint()
    onDrawnChanged: requestPaint()

    Component.onCompleted: Ui.host = QQC2.ApplicationWindow.window ?? Ui.host

    // A rounded rectangle of the radius the core declares, the window of the picture.
    function frame(ctx, x, y, w, h, r) {
        ctx.moveTo(x + r, y);
        ctx.arcTo(x + w, y, x + w, y + h, r);
        ctx.arcTo(x + w, y + h, x, y + h, r);
        ctx.arcTo(x, y + h, x, y, r);
        ctx.arcTo(x, y, x + w, y, r);
        ctx.closePath();
    }

    onPaint: {
        const ctx = getContext("2d");
        ctx.reset();
        if (!drawn) {
            return;
        }
        ctx.lineJoin = "round";
        for (const op of diagram.model[diagram.dark ? "dark" : "light"]) {
            ctx.beginPath();
            if (op.o === "fill" || op.o === "stroke") {
                frame(ctx, op.x, op.y, op.w, op.h, op.r);
            } else {
                op.p.forEach((point, index) =>
                    index === 0 ? ctx.moveTo(point[0], point[1]) : ctx.lineTo(point[0], point[1]));
                if (op.o === "poly") {
                    ctx.closePath();
                }
            }
            if (op.o === "fill" || op.o === "poly") {
                ctx.fillStyle = op.c;
                ctx.fill();
            } else {
                ctx.strokeStyle = op.c;
                ctx.lineWidth = op.lw;
                ctx.lineCap = op.o === "line" && !op.round ? "butt" : "round";
                ctx.setLineDash(op.dash ? op.dash : []);
                ctx.stroke();
            }
        }
    }
}
