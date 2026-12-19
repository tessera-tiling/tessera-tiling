// SPDX-License-Identifier: GPL-3.0-or-later
// RulesDrag.qml
// The rules page in a window that takes real input: the pointer drags one rule's grip onto
// another row and lets it go there, the way a reader reorders the list. QtTest sends the
// events to the window, so the drag handlers and the drop areas see them.
import QtQuick
import QtQuick.Controls as QQC2
import QtTest
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    objectName: "wrapper"
    width: 900
    height: 900
    visible: true

    function say(notice, undoAction, undoName) {
        toast.show(notice, undoAction, undoName);
    }

    RulesPagePanel {
        id: panel
        anchors.fill: parent
    }

    Toast {
        id: toast
    }

    // What the preferences window does with the controller's own toast.
    Connections {
        target: Bus
        function onToast(message, error) {
            toast.show({ text: message, undo: "", failure: error, undoId: "" }, null, "");
        }
        function onToastHidden() {
            toast.hideWindowToast();
        }
    }

    TestCase {
        id: tester
        name: "RulesDrag"
        when: false
    }

    // Drags the grip of the rule row `grip` onto the middle of the rule row `row` and lets
    // it go there. False when the page draws no such grip or row.
    function dragRow(grip, row) {
        const from = tester.findChild(panel, "rules-areas-grip-" + grip);
        const to = tester.findChild(panel, "rules-areas-row-" + row);
        if (!from || !to) {
            return false;
        }
        const start = from.mapToItem(panel, from.width / 2, from.height / 2);
        const end = to.mapToItem(panel, to.width / 2, to.height / 2);
        tester.mouseDrag(panel, start.x, start.y, end.x - start.x, end.y - start.y);
        return true;
    }
}
