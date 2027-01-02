// SPDX-License-Identifier: GPL-3.0-or-later
// PageHeader.qml
// The title row of the page: its title and, right of it, the control a page puts there. The
// organization switch is not here: it sits in the bar under the window's title bar
// (`PreferencesWindow.qml`), where has it.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

RowLayout {
    id: header
    // The title of the page and whether a rich panel covers it.
    required property string title
    required property bool panelOpen

    objectName: "page-header"
    spacing: Translation.values.spacingRelated

    Kirigami.Heading {
        textFormat: Text.PlainText
        objectName: "page-title"
        Layout.fillWidth: true
        visible: !header.panelOpen
        // The level the shell tree declares for the title of the page.
        level: ShellActions.pageHeadingLevel()
        text: header.title
        font.pointSize: Translation.fontPointSizeTitle
        font.weight: Translation.values.weightPageTitle
        // `h1 { line-height: 1.2 }` of the em, not of the font's own line.
        lineHeight: Translation.typography.titleLineHeight
        lineHeightMode: Text.FixedHeight
        // Qt keeps the font's own height for one line whatever `lineHeight` says: a one-line title takes the prototype's.
        Layout.preferredHeight: lineCount > 1 ? implicitHeight : lineHeight
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.Wrap
    }

    Item {
        Layout.fillWidth: true
        visible: header.panelOpen
    }

    // Where a page puts the control that belongs on the title row (the rules page's New rule
    // button).
    readonly property alias trailing: trailingSlot

    RowLayout {
        id: trailingSlot

        objectName: "header.trailing"
        spacing: Translation.values.spacingRelated
    }
}
