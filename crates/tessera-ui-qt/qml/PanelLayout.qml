// SPDX-License-Identifier: GPL-3.0-or-later
// Measure native items only after the delegates for a page have been installed.
// A page may be taller than its viewport. Place it in the scrolling content's
// coordinates so scrolling never changes the result of a layout pass.
import QtQuick
import QtQuick.Layouts
import app.tesseratiling.tessera

QtObject {
    id: layout
    objectName: "panel-layout"
    required property Item panel
    required property bool compact

    property int measurePasses: 0
    property int placePasses: 0
    property bool traceChanges: false
    property string recordedChanges: ""
    property var traceLines: []

    function beginTrace() {
        traceChanges = true;
        traceLines = [];
        recordedChanges = "";
    }
    readonly property int width: Math.round(panel?.availableWidth ?? 0)
    readonly property int height: Math.round(panel?.availableHeight ?? 0)
    readonly property var page: panel?.page ?? null
    readonly property var units: Translation.units

    // Reading the children in a binding also catches a replacement delegate with the same ID.
    // The implicit sizes are watched by their signals: reading one here can change another, and
    // QML drops the update of a binding that asks for itself, so a measurement was lost.
    readonly property var items: {
        const entries = [];
        function visit(item) {
            if (!item.visible)
                return;
            const whole = Ui.placesItself(item);
            if (item.titleOf)
                entries.push({ item, title: true, id: item.titleOf });
            if (item.nodeId)
                entries.push({ item, whole, id: item.nodeId });
            // Its parts stand where the item puts them: the resolver places the item alone.
            if (whole)
                return;
            for (const child of item.children)
                visit(child);
        }
        if (panel && page)
            visit(panel);
        return entries;
    }

    // Rounded up: a text given less than it asks for wraps or is cut.
    function extent(value) {
        return Number.isFinite(value) ? Math.max(0, Math.ceil(value)) : 0;
    }

    property var frames: ({})
    readonly property Item body: items.find(entry => entry.id === page?.id)?.item ?? null

    function nativeLayoutOwns(item) {
        if (!item || item === panel)
            return false;
        for (let parent = item.parent; parent && parent !== panel; parent = parent.parent) {
            if (parent instanceof GridLayout || parent instanceof RowLayout || parent instanceof ColumnLayout)
                return true;
        }
        return false;
    }
    // Coalesce a whole model reset into one measurement after the controls
    // have polished. Do not call back into the controller during a reset.
    onWidthChanged: Qt.callLater(measure)
    onHeightChanged: Qt.callLater(measure)
    onItemsChanged: Qt.callLater(measure)
    onCompactChanged: Qt.callLater(measure)
    onUnitsChanged: Qt.callLater(measure)
    onPageChanged: Qt.callLater(measure)

    function measure() {
        if (!page || !body || width <= 0 || height <= 0)
            return;
        measurePasses += 1;
        if (traceChanges && traceLines.length < 200) {
            traceLines.push("measure #" + measurePasses);
            recordedChanges = traceLines.join("\n");
        }
        // A new width can wrap a label. Re-measure the polished items until
        // the native hints settle, stopping on any repeated set of hints.
        watch();
        const seen = new Set();
        while (seen.size <= items.length) {
            const sizes = {};
            for (const {item, title, whole, id} of items) {
                if (title)
                    continue;
                settle(item, whole);
                sizes[whole ? id + "#whole" : id] = [extent(item.implicitWidth), extent(item.implicitHeight), item.wrapMode ? 1 : 0];
            }
            const key = JSON.stringify(sizes);
            if (seen.has(key))
                break;
            seen.add(key);
            resolve(key);
        }
        place();
    }

    // The height of an item that places its own parts is known once the layouts in it are polished.
    function settle(item, whole) {
        item.ensurePolished();
        if (whole) {
            for (const child of item.children)
                settle(child, true);
        }
    }

    function resolve(sizes) {
        const result = ShellActions.panelFrames(JSON.stringify(units), sizes, width, height, compact);
        frames = result ? JSON.parse(result) : {};
        const content = frames[page.id];
        if (content && panel.scroller)
            panel.scroller.contentHeight = content[1] * 2 + content[3];
        else if (content)
            panel.contentHeight = Math.max(height, content[1] * 2 + content[3]);
        for (const {item, title, id} of items) {
            const rect = frames[id];
            if (!rect || title || !item || item === panel || !item.parent)
                continue;
            // A native layout owns its children's sizes. Give it the solved
            // constraints before it redistributes space after a resize.
            if (item.parent instanceof GridLayout || item.parent instanceof RowLayout || item.parent instanceof ColumnLayout) {
                item.Layout.minimumWidth = item.Layout.maximumWidth = rect[2];
                item.Layout.minimumHeight = item.Layout.maximumHeight = rect[3];
            }
        }
        place();
    }

    // A geometry signal can fire for every child during polish. Coalesce
    // those signals without rebuilding a page-sized binding for each one.
    property var watched: []
    function moved() {
        Qt.callLater(place);
    }
    function resized() {
        Qt.callLater(measure);
    }
    function watch() {
        const next = new Set();
        for (const entry of items) {
            for (let item = entry.item; item && item !== panel && item !== body?.parent; item = item.parent)
                next.add(item);
        }
        for (const item of watched) {
            // A delegate that is gone has no signals left.
            if (!item?.xChanged || next.has(item))
                continue;
            item.implicitWidthChanged.disconnect(resized);
            item.implicitHeightChanged.disconnect(resized);
            item.xChanged.disconnect(moved);
            item.yChanged.disconnect(moved);
            item.widthChanged.disconnect(moved);
            item.heightChanged.disconnect(moved);
        }
        const old = new Set(watched);
        watched = Array.from(next);
        for (const item of watched) {
            if (old.has(item))
                continue;
            item.implicitWidthChanged.connect(resized);
            item.implicitHeightChanged.connect(resized);
            item.xChanged.connect(moved);
            item.yChanged.connect(moved);
            item.widthChanged.connect(moved);
            item.heightChanged.connect(moved);
        }
    }

    function place() {
        if (!body || !body.parent)
            return;
        placePasses += 1;
        const origin = body.parent;
        const polished = new Set();
        function polish(item) {
            if (!item || item === origin || polished.has(item))
                return;
            polish(item.parent);
            item.ensurePolished();
            polished.add(item);
        }
        for (const {item, title, id} of items) {
            const rect = frames[id];
            if (!rect || !item || item === panel || !item.parent || nativeLayoutOwns(item))
                continue;
            polish(item.parent);
            const [x, y, w] = rect;
            // The title of a group stands at the top of its frame, in the band the group keeps.
            const h = title ? item.implicitHeight : rect[3];
            const at = item.parent.mapFromItem(origin, x, y);
            if (traceChanges && traceLines.length < 200) {
                const diffs = [];
                if (item.width !== w)
                    diffs.push("w:" + item.width + "->" + w);
                if (item.height !== h)
                    diffs.push("h:" + item.height + "->" + h);
                if (item.x !== at.x)
                    diffs.push("x:" + item.x + "->" + at.x);
                if (item.y !== at.y)
                    diffs.push("y:" + item.y + "->" + at.y);
                if (diffs.length > 0) {
                    traceLines.push("place #" + placePasses + " " + id + " [" + (item.objectName || "") + "] parent=" + item.parent + " " + diffs.join(" "));
                    recordedChanges = traceLines.join("\n");
                }
            }
            if (item.width !== w)
                item.width = w;
            if (item.height !== h)
                item.height = h;
            if (item.x !== at.x)
                item.x = at.x;
            if (item.y !== at.y)
                item.y = at.y;
        }
        if (panel.placed)
            panel.placed();
    }
}
