// SPDX-License-Identifier: GPL-3.0-or-later
// StyleRestart.qml
// A changed look applies from the next start: say so, and offer the restart. The rows of the
// section and whether a rich panel covers the page are the ones the window hands over.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import app.tesseratiling.tessera

RowLayout {
    id: restart
    // The rows of the section and whether a rich panel covers the page.
    required property var rows
    required property bool panelOpen

    objectName: "style-restart"
    Layout.fillWidth: true
    Layout.fillHeight: false
    visible: ShellActions.panelShowsRestart(restart.panelOpen, restart.rows.restartPending)
    spacing: Translation.values.spacingTight

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "style-restart-text"
        Layout.fillWidth: true
        text: Ui.tr("ui-style-next-start")
        wrapMode: Text.Wrap
    }

    QQC2.Button {
        objectName: "style-relaunch"
        text: Ui.tr("ui-button-relaunch-now")
        onClicked: restart.rows.relaunch()
    }
}
