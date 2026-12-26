// SPDX-License-Identifier: GPL-3.0-or-later
// AreasKeyboard.qml
// The areas page for the keyboard test: the panel inside a window that floats notices like
// `AreasToast.qml`, the way a reader moves and undoes windows with the keyboard only. `tabTo`
// walks the same focus chain the reader walks, `keySpace`/`keyDown`/`keyReturn` press one key on whatever is
// focused (QtTest sends to the window, so the focus chain sees them), and `focused` names the
// control under the reader's fingers. The window pins dark like `PreferencesWindow` does
// (`forceDark`), so one test captures its Undo toast in both themes.
import QtQuick
import QtQuick.Controls as QQC2
import QtTest
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    id: window
    objectName: "wrapper"
    width: 900
    height: 900
    visible: true

    // Whether the window draws a dark theme (QtSvg ignores `prefers-color-scheme`).
    property int forceDark: 0
    Kirigami.Theme.colorSet: Kirigami.Theme.Window
    Kirigami.Theme.inherit: false
    Kirigami.Theme.backgroundColor: forceDark > 0 ? Ui.windowBackgroundDark : undefined
    Kirigami.Theme.alternateBackgroundColor: forceDark > 0 ? Ui.surfaceDark : undefined
    Kirigami.Theme.textColor: forceDark > 0 ? Ui.textDark : undefined
    Kirigami.Theme.disabledTextColor: forceDark > 0 ? Ui.mutedDark : undefined
    Kirigami.Theme.highlightedTextColor: forceDark > 0 ? Ui.windowTextDark : undefined
    readonly property bool dark: forceDark > 0 || (Kirigami.Theme.backgroundColor.hslLightness < 0.5)

    // The control under the reader's fingers ("" when the focus is nowhere), one Tab walking the
    // chain to the control named, and the chain `tabTo` walked (diagnostics).
    property string focused: activeFocusItem ? activeFocusItem.objectName : ""
    property string trace: ""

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
    function keyDown() {
        tester.keyClick(Qt.Key_Down);
        return true;
    }
    function keyReturn() {
        tester.keyClick(Qt.Key_Return);
        return true;
    }

    TestCase {
        id: tester
        name: "AreasKeyboard"
        when: false
    }

    function say(notice, undoAction, undoName, pageId) {
        toast.show(notice, undoAction, undoName, pageId);
    }

    AreasPanel {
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
}
