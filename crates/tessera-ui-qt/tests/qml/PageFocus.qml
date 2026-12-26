// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import app.tesseratiling.tessera

PreferencesWindow {
    fixedWidth: 960
    openHeight: 780

    // Sample after each key so the assertion sees the result of queued layout work.
    property string stopResult: "outside"
    // The controls of the page that had the focus, and the ones that take Tab but never had it.
    property var reached: new Set()
    property string missed: ""

    function startWalk() {
        reached = new Set();
    }

    function listMissed() {
        const names = [];
        const visit = item => {
            if (!item.visible || !item.enabled)
                return;
            if (item.activeFocusOnTab && !reached.has(item))
                names.push(item.objectName + " " + item);
            for (const child of item.children)
                visit(child);
        };
        const find = item => item.objectName === "panel" ? item
            : Array.from(item.children).reduce((found, child) => found ?? find(child), null);
        const page = find(contentItem);
        missed = page ? "" : "no page is open";
        if (page)
            visit(page);
        missed += names.join(", ");
    }

    function sampleFocus() {
        stopResult = "outside";
        const item = activeFocusItem;
        for (let page = item; page; page = page.parent) {
            reached.add(page);
            if (page.objectName !== "panel")
                continue;
            const view = page.scroller ?? page.contentItem;
            const top = item.mapToItem(null, 0, 0).y;
            const bottom = top + item.height;
            const start = view.mapToItem(null, 0, 0).y;
            const end = Math.min(height, start + view.height);
            stopResult = top >= Math.max(0, start) && bottom <= end
                ? "inside" : item + " spans " + top + ".." + bottom + " in " + start + ".." + end;
            return;
        }
    }
}
