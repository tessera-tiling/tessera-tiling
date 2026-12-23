// SPDX-License-Identifier: GPL-3.0-or-later
// RecorderControl.qml
// The shortcut a form row records (a saved session): the core's word for it, then KDE's own
// recorder with the combination the row holds. The row hands over the node, the name a reader
// hears of what the shortcut is for, and the controller that decides what each key means.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kquickcontrols as KQuickControls
import app.tesseratiling.tessera

RowLayout {
    id: root

    property var node: null
    property string name: ""
    property string subject: ""
    required property var controller
    readonly property string nodeId: node?.id ?? ""

    spacing: Translation.values.spacingTight

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: root.name + "-label"
        text: Ui.text(root.node)
        // The recorder says it.
        Accessible.ignored: true
    }

    KQuickControls.KeySequenceItem {
        objectName: root.name
        readonly property bool recording: !!(helper && helper.isRecording)
        readonly property string held: TextCatalog.sequence(root.node?.value ?? "")
        // KDE keeps the recording in a private helper. Read once: `data` has no change signal.
        property var helper: null
        enabled: root.node?.enabled ?? false
        showClearButton: false
        showCancelButton: false
        checkForConflictsAgainst: KQuickControls.ShortcutType.None
        multiKeyShortcutsAllowed: false
        Accessible.name: root.node?.accessibleName ?? Ui.text(root.node)
        Accessible.description: root.subject

        function part(matches) {
            for (let i = 0; i < data.length; ++i) {
                if (matches(data[i]))
                    return data[i];
            }
            return null;
        }

        // The shim hands each key here before KDE's own filter: the core's grammar decides.
        function captureKey(key, modifiers, pressed) {
            if (!recording)
                return false;
            const heard = JSON.parse(root.controller.capture(key, modifiers, pressed));
            if (heard.next === "listen")
                return true;
            if (heard.next !== "leave")
                forceActiveFocus();
            // KDE's button records while it is checked.
            const button = part(item => item.checkable === true);
            button.checked = false;
            keySequence = held;
            if (heard.next === "leave") {
                const forward = (modifiers & Qt.ShiftModifier) === 0;
                button.nextItemInFocusChain(forward).forceActiveFocus(forward ? Qt.TabFocusReason : Qt.BacktabFocusReason);
            }
            // Last: the page draws the row again, and this control can go with the old one.
            if (heard.text !== null)
                root.controller.edit(root.nodeId, heard.text);
            return true;
        }

        onHeldChanged: if (!recording) keySequence = held
        Component.onCompleted: {
            helper = part(item => item.isRecording !== undefined);
            keySequence = held;
        }
    }
}
