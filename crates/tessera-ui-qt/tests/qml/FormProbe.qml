// SPDX-License-Identifier: GPL-3.0-or-later
// FormProbe.qml
// The row delegates of the pages outside the rows model, at widths the test chooses: a number
// row as wide as a page and one as narrow as a phone, a radio row with help for its first
// option only, and a fold with a summary.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import app.tesseratiling.tessera

Window {
    width: 700
    height: 900
    visible: true

    Column {
        width: parent.width

        NumberRow {
            objectName: "probe-wide"
            width: 640
            label: "Margin"
            description: "Between the windows."
            unit: "px"
            unitObjectName: "probe-wide-unit"
            from: 0
            to: 40
        }

        NumberRow {
            objectName: "probe-narrow"
            width: 300
            label: "Margin"
            description: "Between the windows."
            unit: "px"
            from: 0
            to: 40
        }

        RadioRow {
            objectName: "probe-radio"
            width: 640
            title: "Show notices on"
            options: ["Overlay", "Plasma notifications"]
            descriptions: ["A short card in the middle of the monitor."]
            selected: 0
        }

        FormDelegateCollapsible {
            objectName: "probe-fold"
            width: 640
            label: "Each side"
            summary: "10 px on every side"
        }

        // The shapes a heading can take, to find the one a reader hears as a heading.
        Item {
            objectName: "probe-heading-item"
            width: 640
            height: 20
            Accessible.role: Accessible.Heading
            Accessible.name: "Item"
        }

        RowLayout {
            objectName: "probe-heading-row"
            width: 640
            Accessible.role: Accessible.Heading
            Accessible.name: "RowLayout"
        }

        QQC2.Label {
            objectName: "probe-heading-label"
            text: "Label"
            Accessible.role: Accessible.Heading
        }

        GroupHeading {
            objectName: "probe-heading-group"
            width: 640
            title: "GroupHeading"
        }
    }
}
