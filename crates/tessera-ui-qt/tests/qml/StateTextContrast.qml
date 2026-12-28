// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    id: window
    objectName: "state-text-window"
    width: 900
    height: 800
    visible: true
    property bool compact: false
    property bool dark: false
    property color pageGround: Kirigami.Theme.backgroundColor
    readonly property bool moreContrast: Qt.styleHints.accessibility?.contrastPreference === Qt.HighContrast
    Component.onCompleted: Ui.host = window

    readonly property var failure: ({id: "failure", name: "reason", key: "failure", kind: "Note", level: "failure", failure: true, text: "Failure text", children: []})
    readonly property var copyNode: ({id: "copy", name: "copy", kind: "Group", children: [failure]})
    readonly property var rowNode: ({id: "row", name: "row", key: "contrast", kind: "ListRow", axis: "horizontal", children: [copyNode], minHeight: "", gap: "related"})
    readonly property var problem: ({id: "problem", name: "row", key: "contrast", kind: "ListRow", failure: true, text: "Problem failure", children: []})
    readonly property var problemsCard: ({id: "warnings/card", name: "card", kind: "Card", children: [problem]})
    readonly property var warnings: ({id: "warnings", name: "group", key: "warnings", kind: "Group", text: "Warnings", children: [problemsCard]})
    readonly property var status: ({id: "status", name: "status", kind: "Note", level: "failure", text: "About failure", children: []})
    readonly property var tree: ({id: "page", name: "page", kind: "Page", children: [warnings, status]})
    QtObject { id: controller }

    ColumnLayout {
        anchors.fill: parent
        SettingsCell {
            modelData: "row"
            index: 0
            specs: ({row: {type: "row", node: window.rowNode, group: null, position: 0, count: 1}})
            drawn: null
            model: ({})
            pageCards: false
            dark: false
            controller: controller
        }
        TreeNodeView {
            node: ({id: "tree-failure", kind: "Note", failure: true, text: "Tree failure", children: []})
            controller: controller
        }
        AboutPanel {
            id: about
            Layout.fillWidth: true
            Layout.fillHeight: true
        }
    }
    Timer {
        interval: 200
        running: true
        onTriggered: {
            about.model = {tree: window.tree, drawn: null, dialog: null};
            about.show(about.flatten(window.tree));
        }
    }
}
