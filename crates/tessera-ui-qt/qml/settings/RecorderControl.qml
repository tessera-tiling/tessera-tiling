// SPDX-License-Identifier: GPL-3.0-or-later
// RecorderControl.qml
// The shortcut a form row records (a saved session): the core's word for it, then KDE's own
// recorder with the combination the row holds. The row hands over the node and the controller that
// decides what each key means.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kquickcontrols as KQuickControls
import app.tesseratiling.tessera

RowLayout {
    id: root

    property var node: null
    property string name: ""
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
        // The core says which row records; KDE's button follows it.
        readonly property bool recording: root.node?.recording === true
        // A key is being answered: the answer at the end is all the core hears.
        property bool answering: false
        readonly property string held: TextCatalog.sequence(root.node?.value ?? "")
        // KDE's button. Read once: `data` has no change signal.
        property var button: null
        enabled: root.node?.enabled ?? false
        showClearButton: false
        showCancelButton: false
        checkForConflictsAgainst: KQuickControls.ShortcutType.None
        multiKeyShortcutsAllowed: false
        Accessible.name: root.node?.reader?.name ?? ""
        Accessible.description: root.node?.reader?.description ?? ""

        Binding {
            target: root.buttonText === "" ? null : recorder.button
            property: "objectName"
            value: root.name + "-action"
        }
        Binding {
            target: root.buttonText === "" ? null : recorder.button
            property: "text"
            value: root.buttonText
            when: !recorder.recording
        }

        // KDE's button, which records while it is checked.
        function findButton() {
            for (let i = 0; i < data.length; ++i) {
                if (data[i].checkable === true)
                    return data[i];
            }
            return null;
        }

        onRecordingChanged: {
            if (!button)
                return;
            if (recording) {
                startCapturing();
            } else {
                button.checked = false;
                keySequence = held;
            }
        }

        // A redraw that replaces this control takes its focus too, and the new one has the same
        // node id. Only a control still in the window after the redraw reports.
        function report() {
            if (Window.window && button.checked !== recording)
                root.controller.toggle(root.nodeId, button.checked);
        }

        Connections {
            target: recorder.button
            // A press or a lost focus; a recording the core started or ended is no input.
            function onCheckedChanged() {
                if (!recorder.answering)
                    Qt.callLater(recorder.report);
            }
            // KDE unchecks on a lost `focus` only. A move to a control of another focus scope
            // takes the active focus and leaves `focus`, so the button would go on recording.
            // A list or a loader that takes the focus while a page opens has no focus reason.
            function onActiveFocusChanged() {
                const button = recorder.button;
                if (!button.activeFocus && button.Window.activeFocusItem?.focusReason !== undefined)
                    button.checked = false;
            }
        }

        // This item reads no key: with the focus on KDE's button, Space records again.
        onActiveFocusChanged: if (activeFocus && button) button.forceActiveFocus(Qt.TabFocusReason)

        // The shim hands each key here before KDE's own filter: the core's grammar decides.
        function captureKey(key, modifiers, pressed) {
            if (!recording)
                return false;
            const heard = JSON.parse(root.controller.capture(key, modifiers, pressed));
            if (heard.next === "listen")
                return true;
            // KDE's button gives the focus up when its recording ends.
            answering = true;
            button.checked = false;
            keySequence = held;
            if (heard.next === "leave") {
                const forward = (modifiers & Qt.ShiftModifier) === 0;
                button.nextItemInFocusChain(forward).forceActiveFocus(forward ? Qt.TabFocusReason : Qt.BacktabFocusReason);
            } else {
                forceActiveFocus();
            }
            answering = false;
            // Last: the page draws the row again, and this control can go with the old one.
            if (heard.text !== null)
                root.controller.edit(root.nodeId, heard.text);
            else
                root.controller.toggle(root.nodeId, false);
            return true;
        }

        onHeldChanged: if (!recording) keySequence = held
        Component.onCompleted: {
            button = findButton();
            // KDE's button has the focus, so a reader hears it and not this item.
            button.Accessible.name = Qt.binding(() => recorder.Accessible.name);
            button.Accessible.description = Qt.binding(() => recorder.Accessible.description);
            keySequence = held;
            // The row is drawn anew while it records: the core's state stands.
            if (recording)
                startCapturing();
        }
    }
}
