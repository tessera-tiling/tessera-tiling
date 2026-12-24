// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import app.tesseratiling.tessera

PreferencesWindow {
    fixedWidth: 960
    openHeight: 780

    // Sample after each key so the assertion sees the result of queued layout work.
    property string stopResult: "outside"
    property bool reachedSwitch: false

    function sampleFocus() {
        stopResult = "outside";
        const item = activeFocusItem;
        for (let page = item; page; page = page.parent) {
            if (page.objectName !== "panel")
                continue;
            const view = page.scroller ?? page.contentItem;
            const top = item.mapToItem(null, 0, 0).y;
            const bottom = top + item.height;
            const start = view.mapToItem(null, 0, 0).y;
            const end = Math.min(height, start + view.height);
            stopResult = top >= Math.max(0, start) && bottom <= end
                ? "inside" : item + " spans " + top + ".." + bottom + " in " + start + ".." + end;
            if (item.objectName === "rules-small-windows-switch")
                reachedSwitch = true;
            return;
        }
    }
}
