// SPDX-License-Identifier: GPL-3.0-or-later
// PageList.qml
// The rows of the open section, in a box of their own: the scroll bar sits at its right edge
// and the rows keep a constant gutter for it (a margin that followed the overflow would
// loop: it changes the width, the width the content height), so it never covers the border of
// a card. The rows of the section and the panel open over the page are the ones the window
// hands over; the list is exposed, so the window can scroll to a row.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import app.tesseratiling.tessera

Item {
    id: pageBox
    // The rows of the section and the panel open over the page.
    required property var rowsModel
    required property string panel

    // The list of the rows, so the window can scroll to one of them.
    readonly property alias list: page

    objectName: "page-box"
    visible: pageBox.panel === ""
    Layout.fillWidth: true
    Layout.fillHeight: true

    ListView {
        id: page

        objectName: "page"
        anchors.fill: parent
        anchors.rightMargin: pageBar.implicitWidth
        clip: true
        // Every row exists, so the accessibility tree and the tests see them all.
        cacheBuffer: SettingsPolicy.pageCache()
        // Rows of one group touch: the card behind them is one piece (CardSegment).
        spacing: Translation.spacingNone
        // The pages that draw their rows themselves have no copy here.
        model: ShellActions.panelKeepsRowModel(pageBox.panel) ? pageBox.rowsModel : null
        reuseItems: false
        boundsBehavior: Flickable.StopAtBounds
        QQC2.ScrollBar.vertical: pageBar

        delegate: RowDelegate {
            rowsModel: pageBox.rowsModel
        }
    }

    QQC2.ScrollBar {
        id: pageBar

        anchors.top: parent.top
        anchors.bottom: parent.bottom
        anchors.right: parent.right
        policy: QQC2.ScrollBar.AsNeeded
    }
}
