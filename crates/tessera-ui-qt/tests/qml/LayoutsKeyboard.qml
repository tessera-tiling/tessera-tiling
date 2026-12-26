// SPDX-License-Identifier: GPL-3.0-or-later
// LayoutsKeyboard.qml
// The layouts page in a window that takes real input: a selected page tab stands before the
// panel (the way the sidebar's current section stands before the page), `tabTo` walks the
// focus chain a reader walks from it, `keySpace` presses Space on whatever is focused, and
// `focused` names the control under the reader's fingers with the words a screen reader says
// for it (`focusedName`).
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import QtTest
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    id: window
    objectName: "wrapper"
    width: 1400
    height: 900
    visible: true

    // The control under the reader's fingers ("" when the focus is nowhere) with the words a
    // screen reader says for it, one Tab walking the chain to the control named, and the chain
    // `tabTo` walked (diagnostics).
    property string focused: activeFocusItem ? activeFocusItem.objectName : ""
    property string focusedName: activeFocusItem && activeFocusItem.Accessible ? (activeFocusItem.Accessible.name || "") : ""
    property string trace: ""
    // The ring is the one child of the ground a cycle row draws behind itself.
    readonly property var cycleRing: activeFocusItem?.background?.children[0] ?? null
    readonly property real cycleRingWidth: cycleRing?.border?.width ?? 0
    readonly property bool cycleRingHasFocusColor: Qt.colorEqual(cycleRing?.border?.color ?? "transparent", Translation.colorFocus)

    // The selected page tab takes the fingers, as the sidebar's current section does.
    function focusTab() {
        pageTab.forceActiveFocus();
        return true;
    }

    // `invoke_text` hands the root a `method(text, number)`: the number is a kept spare, and the
    // `trace` is the chain `tabTo` walked (diagnostics).
    function tabTo(name, _at) {
        let steps = [focused];
        for (let i = 0; i < 60; i++) {
            if (focused === name) {
                trace = steps.join(" | ");
                return true;
            }
            tester.keyClick(Qt.Key_Tab);
            steps.push(focused);
        }
        trace = steps.join(" | ");
        return focused === name;
    }
    function keySpace() {
        tester.keyClick(Qt.Key_Space);
        return true;
    }

    TestCase {
        id: tester
        name: "LayoutsKeyboard"
        when: false
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        QQC2.Button {
            id: pageTab

            objectName: "page-tab"
            Layout.fillWidth: true
            text: "Layouts"
            Accessible.role: Accessible.PageTab
            Accessible.name: text
        }

        LayoutGalleryPanel {
            id: panel

            objectName: "layouts-panel"
            Layout.fillWidth: true
            Layout.fillHeight: true
        }
    }
}
