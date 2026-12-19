// SPDX-License-Identifier: GPL-3.0-or-later
// AreasToast.qml
// The areas page in a window that floats notices the way the preferences window does: `say`
// shows them in a `Toast`, so the report of a move and its Undo are observable.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    objectName: "wrapper"
    width: 900
    height: 900
    visible: true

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
