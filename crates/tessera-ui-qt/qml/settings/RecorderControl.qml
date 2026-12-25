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
    // What KDE's button says while it does not record, in place of the word before it.
    property string buttonText: ""
    required property var controller
    readonly property string nodeId: node?.id ?? ""

    spacing: Translation.values.spacingTight

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: root.name + "-label"
        text: Ui.text(root.node)
        visible: root.buttonText === ""
        // The recorder says it.
        Accessible.ignored: true
    }

    KQuickControls.KeySequenceItem {
        id: recorder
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

        Binding {
            target: root.buttonText === "" ? null : recorder.recordButton()
            property: "objectName"
            value: root.name + "-action"
        }
        Binding {
            target: root.buttonText === "" ? null : recorder.recordButton()
            property: "text"
            value: root.buttonText
            when: !recorder.recording
        }

        // KDE's button, which records while it is checked.
        function recordButton() {
            return part(item => item.checkable === true);
        }

        // This item reads no key: with the focus on KDE's button, Space records again.
        onActiveFocusChanged: if (activeFocus) recordButton().forceActiveFocus(Qt.TabFocusReason)

        // The shim hands each key here before KDE's own filter: the core's grammar decides.
        function captureKey(key, modifiers, pressed) {
            if (!recording)
                return false;
            const heard = JSON.parse(root.controller.capture(key, modifiers, pressed));
            if (heard.next === "listen")
                return true;
            // KDE's button gives the focus up when its recording ends.
            const button = recordButton();
            button.checked = false;
            keySequence = held;
            if (heard.next === "leave") {
                const forward = (modifiers & Qt.ShiftModifier) === 0;
                button.nextItemInFocusChain(forward).forceActiveFocus(forward ? Qt.TabFocusReason : Qt.BacktabFocusReason);
            } else {
                forceActiveFocus();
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
