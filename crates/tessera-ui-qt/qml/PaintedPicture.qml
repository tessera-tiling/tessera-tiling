// SPDX-License-Identifier: GPL-3.0-or-later
// A picture the core painted: `ops` holds its calls in pixels of the picture, as
// `preferences/pictures/diagram.rs` records them, and the canvas replays them. The strokes have
// round caps and joins, as the other providers draw them.

import QtQuick

Canvas {
    property var ops: []
    // How many pixels one pixel of the picture takes.
    property real zoom: 1
    onOpsChanged: requestPaint()
    onZoomChanged: requestPaint()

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
        ctx.scale(zoom, zoom);
        ctx.lineJoin = "round";
        ctx.textAlign = "center";
        ctx.textBaseline = "middle";
        for (const op of ops) {
            if (op.o === "text") {
                ctx.font = (op.bold ? "bold " : "") + op.size + 'px "' + Qt.application.font.family + '"';
                ctx.fillStyle = op.c;
                ctx.fillText(op.text, op.x, op.y);
                continue;
            }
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
