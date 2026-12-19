// SPDX-License-Identifier: GPL-3.0-or-later
// CompactProbe.qml
// The row delegates in a compact window at core-defined widths.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    width: @COMPACT_WIDTH@
    height: 900
    visible: true

    property bool compact: true

    Column {
        width: parent.width

        SwitchRow {
            objectName: "probe-switch"
            width: @TIGHT_WIDTH@
            label: "Allow AI agents to connect"
            description: "Off by default."
        }

        NumberRow {
            objectName: "probe-number"
            width: @TIGHT_WIDTH@
            label: "Margin"
            description: "Between the windows."
            unit: "px"
            unitObjectName: "probe-number-unit"
            from: 0
            to: 40
        }

        NumberRow {
            objectName: "probe-tight"
            width: @NARROW_WIDTH@
            label: "Margin"
            unit: "px"
            unitObjectName: "probe-tight-unit"
            from: 0
            to: 40
        }
    }
}
