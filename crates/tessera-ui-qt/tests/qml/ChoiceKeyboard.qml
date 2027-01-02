// SPDX-License-Identifier: GPL-3.0-or-later
// ChoiceKeyboard.qml
// A list row between two buttons in a window that takes real input: `pressKey` clicks a key on what
// has the focus, `focused` names that control, and `chosen` is the option the row reported last.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import QtTest
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    id: window
    objectName: "wrapper"
    width: 700
    height: 500
    visible: true

    property string focused: activeFocusItem ? activeFocusItem.objectName : ""
    property int chosen: -1

    function pressKey(_name, key) {
        tester.keyClick(key);
        return true;
    }

    TestCase {
        id: tester
        name: "ChoiceKeyboard"
        when: false
    }

    ColumnLayout {
        anchors.fill: parent

        QQC2.Button {
            objectName: "before"
            text: "Before"
        }
        ChoiceRow {
            objectName: "list"
            Layout.fillWidth: true
            formRow: true
            label: "Too many windows"
            description: "What happens to the windows that do not fit."
            model: ["Move", "Float", "Stack"]
            selected: Math.max(0, window.chosen)
            onActivated: index => window.chosen = index
        }
        QQC2.Button {
            objectName: "after"
            text: "After"
        }
    }
}
