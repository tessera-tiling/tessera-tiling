// SPDX-License-Identifier: GPL-3.0-or-later
// LayoutsDrag.qml
// The Layouts page in a window that takes real input: the pointer drags one cycle row's grip
// onto another row and lets it go there, or presses Escape before it lets go. QtTest sends the
// events to the window, so the drag handler and the drop areas see them.
import QtQuick
import QtQuick.Controls as QQC2
import QtTest
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    objectName: "wrapper"
    width: 1200
    height: 900
    visible: true

    LayoutGalleryPanel {
        id: panel
        anchors.fill: parent
    }
    property alias shown: panel
    PanelLayout {
        panel: shown
        compact: false
    }

    // What the window held when the drag pressed Escape: whether it was active, its focus item and
    // whether the drag was on (diagnostics).
    property string trace: ""

    TestCase {
        id: tester
        name: "LayoutsDrag"
        when: false
    }

    // Drags the grip of the cycle row `from` onto the middle of the row `to` ("from|to", two
    // layout keys). With `cancel` set it presses Escape while the drag is over the row, then
    // lets go. False when the page draws no such grip or row.
    function dragRow(pair, cancel) {
        const keys = pair.split("|");
        const from = tester.findChild(panel, "layout-grip-" + keys[0]);
        const to = tester.findChild(panel, "layout-card-" + keys[1]);
        if (!from || !to) {
            return false;
        }
        const start = from.mapToItem(panel, from.width / 2, from.height / 2);
        const end = to.mapToItem(panel, to.width / 2, to.height / 2);
        if (!cancel) {
            tester.mouseDrag(panel, start.x, start.y, end.x - start.x, end.y - start.y);
            return true;
        }
        tester.mousePress(panel, start.x, start.y);
        const steps = 10;
        for (let step = 1; step <= steps; ++step) {
            tester.mouseMove(panel, start.x + (end.x - start.x) * step / steps,
                start.y + (end.y - start.y) * step / steps);
        }
        trace = "active " + active + ", focus " + (activeFocusItem ? activeFocusItem.objectName : "none")
            + ", drag " + from.Drag.active;
        tester.keyClick(Qt.Key_Escape);
        tester.mouseRelease(panel, end.x, end.y);
        return true;
    }

    // Clicks the cycle row `key` past its grip, as a reader picks it, and runs no turn of the event
    // loop (`unused` fills the second argument every caller passes).
    // False when the page draws no such row.
    function clickRow(key, unused) {
        const row = tester.findChild(panel, "layout-card-" + key);
        if (!row) {
            return false;
        }
        const at = row.mapToItem(panel, row.width * 3 / 4, row.height / 2);
        tester.mouseClick(panel, at.x, at.y);
        return true;
    }

    // Clicks the cycle row `key`, then presses Alt+Down.
    function clickThenAltDown(key, unused) {
        if (!clickRow(key, unused)) {
            return false;
        }
        // A reader's next key comes after the page has been drawn again.
        tester.wait(0);
        tester.keyClick(Qt.Key_Down, Qt.AltModifier);
        return true;
    }
}
