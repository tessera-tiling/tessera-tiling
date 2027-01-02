// SPDX-License-Identifier: GPL-3.0-or-later
// LayoutsAttach.qml
// The Layouts page in a window, with a count of how often the page is read for its layout while
// its setting rows move to their groups.
import QtQuick
import QtQuick.Controls as QQC2
import QtTest
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    objectName: "wrapper"
    width: 1200
    height: 900
    visible: true

    RowsModel {
        id: rows
    }

    LayoutGalleryPanel {
        id: shown
        anchors.fill: parent
        rowsModel: rows
    }

    PanelLayout {
        id: solved
        panel: shown
        compact: false
        property int reads: 0
        onItemsChanged: reads += 1
    }

    // Holds the rows between their groups.
    Item {
        id: apart
    }

    TestCase {
        id: tester
        name: "LayoutsAttach"
        when: false
    }

    // What the last `attachRows` did: the rows it moved, the rows it left in `apart`, and how often
    // the page was read meanwhile.
    property int moved: 0
    property int leftApart: 0
    property int reads: 0

    function fillRows() {
        rows.refresh();
    }

    // Takes every row out of its group, then has the page put them back.
    function attachRows() {
        const list = tester.findChild(shown, "layouts-rows");
        for (let i = 0; i < list.count; ++i)
            list.objectAt(i).parent = apart;
        moved = apart.children.length;
        const before = solved.reads;
        list.attach();
        reads = solved.reads - before;
        leftApart = apart.children.length;
    }
}
