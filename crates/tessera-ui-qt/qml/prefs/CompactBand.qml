// SPDX-License-Identifier: GPL-3.0-or-later
// CompactBand.qml
// The band of the compact window: the selector of the sections, under the header (the sidebar
// is gone, and the search with it). The model of the sections and the open section are the ones
// the window hands over; the section the reader picks goes back to the window.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Rectangle {
    id: band
    // The model of the sections, the open section and the compact form of the window.
    required property var sections
    required property int section
    required property bool compact

    // The reader picked a section.
    signal sectionChosen(int index)

    objectName: "section-band"
    visible: band.compact
    Layout.fillWidth: true
    implicitHeight: bandColumn.implicitHeight + 2 * Translation.measureBandBlockInset
    color: Kirigami.Theme.backgroundColor
    Kirigami.Theme.colorSet: Kirigami.Theme.View
    Kirigami.Theme.inherit: false

    ColumnLayout {
        id: bandColumn

        anchors.fill: parent
        anchors.margins: Translation.measureBandBlockInset
        anchors.leftMargin: Translation.measureBandInlineInset
        anchors.rightMargin: Translation.measureBandInlineInset
        spacing: Translation.spacingBand

        QQC2.Label {
            textFormat: Text.PlainText
            objectName: "section-label"
            text: Ui.tr("ui-nav-section-label")
            font: Kirigami.Theme.smallFont
            color: Ui.mutedText
        }

        ChoiceBox {
            id: sectionChoice
            objectName: "section-choice"
            Layout.fillWidth: true
            model: band.sections
            textRole: "choice"
            currentIndex: band.section
            Accessible.name: Ui.tr("ui-nav-sections-label")
            onActivated: index => band.sectionChosen(index)
        }
    }
}
