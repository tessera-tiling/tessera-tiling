// SPDX-License-Identifier: Elastic-2.0
// Tessera example layout: "Two Columns".
//
// Contract: `layout()` custom-layout contract (upstream tag v0.24.3)
// (tag v0.24.3, commit 0bc5f6a37db84963baffd0b78815831421980735),
// shipped through Tessera protocol version 1 (`PROTOCOL_VERSION` in
// `crates/tessera-pro/protocol`).
//
// Behaviour:
//   * 0 windows -> empty assignment map.
//   * 1 window  -> fills the whole screen frame.
//   * n windows -> the first window in the provided order takes the left
//                  column (full height); the remaining windows stack
//                  top-to-bottom in the right column.
//   * The two columns have the same width (within 1 px when the usable
//                  width is odd), separated by a 1 px gap.
//
// All frames are global (root-window) coordinates in whole pixels. Geometry is
// computed with integers only, so the returned values are already rounded.

function layout() {
    var GAP = 1;

    return {
        name: "Two Columns",

        initialState: {},

        // Called with (windows, screenFrame, state, extendedFrames). Only the
        // first two arguments are used here; extra arguments are ignored.
        getFrameAssignments: function (windows, screenFrame) {
            var frames = {};

            if (!windows || windows.length === 0) {
                return frames;
            }

            var x = Math.round(screenFrame.x);
            var y = Math.round(screenFrame.y);
            var width = Math.round(screenFrame.width);
            var height = Math.round(screenFrame.height);

            // Degenerate screen: hand back the screen frame unchanged rather
            // than producing negative widths.
            if (screenFrame.width <= GAP || height <= 0) {
                frames[windows[0].id] = { x: x, y: y, width: width, height: height };
                return frames;
            }

            if (windows.length === 1) {
                frames[windows[0].id] = { x: x, y: y, width: width, height: height };
                return frames;
            }

            var usable = width - GAP;
            var leftWidth = Math.floor(usable / 2);
            var rightWidth = usable - leftWidth;
            var rightX = x + leftWidth + GAP;

            frames[windows[0].id] = {
                x: x,
                y: y,
                width: leftWidth,
                height: height,
                isMain: true
            };

            var column = windows.slice(1);
            var count = column.length;
            var slotHeight = Math.floor(height / count);
            var offset = 0;

            for (var i = 0; i < count; i += 1) {
                // The last window absorbs the rounding remainder so the column
                // always ends exactly at the bottom edge of the screen frame.
                var frameHeight = i === count - 1 ? height - offset : slotHeight;

                frames[column[i].id] = {
                    x: rightX,
                    y: y + offset,
                    width: rightWidth,
                    height: frameHeight,
                    isMain: false,
                    unconstrainedDimension: "horizontal"
                };

                offset += slotHeight;
            }

            return frames;
        }
    };
}
