// SPDX-License-Identifier: GPL-3.0-or-later
// PanelButtons.qml
// The row that opens the panel of the section, or goes back from the panel that is open. The
// role of the panel, whether the panel is open and the title of it are the ones the window
// hands over; the panel the reader picks goes back to the window.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import app.tesseratiling.tessera

RowLayout {
    id: buttons
    // The role of the panel of the section, the panel that is open, whether that panel is part
    // of the page and the title of the panel.
    required property string role
    required property string panel
    required property bool panelOpen
    required property bool inline
    required property string title

    // The reader opened the panel of the section, or went back from it.
    signal panelChosen(string role)

    Layout.fillWidth: true
    Layout.fillHeight: false
    visible: buttons.panelOpen || buttons.title !== ""

    QQC2.Button {
        objectName: "open-panel"
        visible: ShellActions.panelOffersOpen(buttons.panel !== "", buttons.inline, buttons.title !== "")
        text: buttons.title !== "" ? Ui.tr(buttons.title) : ""
        Accessible.name: text
        onClicked: buttons.panelChosen(buttons.role)
    }

    QQC2.Button {
        objectName: "panel-back"
        visible: buttons.panelOpen
        icon.name: "go-previous"
        text: Ui.tr("ui-nav-back")
        Accessible.name: text
        onClicked: buttons.panelChosen(ShellActions.panelBackRole())
    }
}
