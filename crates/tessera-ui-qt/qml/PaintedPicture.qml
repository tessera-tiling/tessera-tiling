// SPDX-License-Identifier: GPL-3.0-or-later
// A picture the core painted: `ops` holds its calls in pixels of the picture, as
// `preferences/pictures/diagram.rs` records them, and `Ui.replay` draws them.

import QtQuick

Canvas {
    property var ops: []
    // How many pixels one pixel of the picture takes.
    property real zoom: 1
    onOpsChanged: requestPaint()
    onZoomChanged: requestPaint()

    onPaint: {
        const ctx = getContext("2d");
        ctx.reset();
        ctx.scale(zoom, zoom);
        Ui.replay(ctx, ops);
    }
}
