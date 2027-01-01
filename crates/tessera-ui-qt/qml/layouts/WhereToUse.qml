// SPDX-License-Identifier: GPL-3.0-or-later
// WhereToUse.qml
// "Where to use": the switches that put the layouts in use, then the table of the areas and
// the monitors. The node of the group, the table it declares and the controller that carries
// what the reader did back are the ones the page hands over.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Item {
    readonly property string nodeId: where?.id ?? ""
    id: group
    // The node of the group, the table it declares, the compact form of the window and the
    // controller that carries what the reader did back.
    required property var where
    required property var table
    required property var head
    property bool dark: false
    property bool contrast: false
    required property bool compact
    required property var controller

    objectName: "layouts-where"
    Layout.fillWidth: true
    visible: group.where !== null

    // The title with its rule, as the other groups of the page draw theirs.
    GroupHeading {
        readonly property string titleOf: group.nodeId
        objectName: "layouts-where-heading"
        title: Ui.text(group.where)
    }

    FormListCard {
        readonly property string nodeId: Ui.part(group.where, "form")?.id ?? ""
        Layout.fillWidth: true
        Repeater {
            model: Ui.parts(Ui.part(group.where, "form"), "row")

            SwitchRow {
                id: switchRow

                required property var modelData
                readonly property var control: Ui.part(modelData, "control")
                readonly property string nodeId: modelData?.id ?? ""
                controlNodeId: control?.id ?? ""
                descriptionNodeId: Ui.part(modelData, "description")?.id ?? ""
                readonly property string anchorKey: modelData.key
                objectName: "layouts-switch-" + modelData.key
                Layout.fillWidth: true
                formRow: true
                sideHelp: true
                compact: true
                label: Ui.text(control)
                description: Ui.text(Ui.part(modelData, "description"))
                checked: control !== null && control.checked === true
                Accessible.name: label
                Accessible.description: description
                onToggled: {
                    group.controller.toggle(control.id, checked);
                    checked = Qt.binding(() => switchRow.control !== null && switchRow.control.checked === true);
                }
            }
        }
    }

    // The table: the monitors across (named only when there are several), one line for
    // each area with a choice of layout in each cell.
    ColumnLayout {
        readonly property string nodeId: group.table?.id ?? ""
        readonly property bool placesItself: true
        id: whereTable
        objectName: "layouts-where-table"
        Layout.fillWidth: true
        // The table stops at the width of the cycle above it: its rows pair each area with its
        // choice instead of stretching the choice to the far edge of the window.
        Layout.maximumWidth: ShellActions.assignmentTableWidth(JSON.parse(ShellActions.splitCells(false)).maxWidth, Translation.values.spacingControlPadH)
        spacing: Ui.space(group.table?.gap)
        // One width for the area column and for each monitor column: the header and every row
        // take it, so a monitor's name stands over its choices.
        readonly property real cellWidth: {
            const rows = Ui.parts(group.table, "row");
            const cells = rows.length > 0 ? Ui.parts(rows[0], "line") : [];
            return Ui.measure(cells.length > 0 ? Ui.part(cells[0], "cell")?.size : null);
        }

        RowLayout {
            readonly property string nodeId: group.head?.id ?? ""
            id: headRow
            objectName: "layouts-where-head"
            Layout.fillWidth: true
            visible: group.head !== null && (group.compact ? group.head.visibleCompact : group.head.visibleWide)
            spacing: group.head ? group.head.lookBox.gap : Translation.spacingNone
            readonly property var columns: Ui.parts(group.head, "column")

            Item {
                objectName: "layouts-where-head-spacer"
                Layout.preferredWidth: whereTable.cellWidth
            }

            Repeater {
                model: headRow.columns

                QQC2.Label {
                    textFormat: Text.PlainText
                    readonly property string nodeId: modelData?.id ?? ""
                    required property var modelData
                    objectName: "layouts-where-column-" + modelData.key
                    Layout.fillWidth: true
                    Layout.preferredWidth: whereTable.cellWidth
                    elide: Text.ElideRight
                    font.weight: Ui.weight(modelData)
                    text: modelData.text
                }
            }
        }

        Repeater {
            model: Ui.parts(group.table, "row")

            GridLayout {
                readonly property string nodeId: modelData?.id ?? ""
                id: line

                required property var modelData
                // Each line is one monitor: its choice, led by the name of the monitor in the compact form.
                readonly property var cells: Ui.parts(modelData, "line")
                objectName: "layouts-where-row-" + modelData.key
                Layout.fillWidth: true
                columns: ShellActions.whereLineColumns(group.compact, cells.length)
                columnSpacing: line.modelData.lookBox.gap
                rowSpacing: line.modelData.lookBox.gap

                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "layouts-where-area-" + line.modelData.key
                    Layout.preferredWidth: group.compact ? -1 : whereTable.cellWidth
                    Layout.fillWidth: group.compact
                    wrapMode: Text.Wrap
                    font.weight: Ui.weight(line.modelData)
                    text: line.modelData.text
                }

                Repeater {
                    model: line.cells

                    ColumnLayout {
                        readonly property string nodeId: modelData?.id ?? ""
                        id: cell

                        required property var modelData
                        required property int index
                        objectName: "layouts-where-cell-" + line.modelData.key + "-" + cell.modelData.key
                        readonly property var choice: Ui.part(modelData, "cell")
                        // The monitor the cell is for, named under the area when the
                        // header is not there.
                        readonly property var monitor: Ui.part(modelData, "monitor")
                        Layout.fillWidth: true
                        Layout.preferredWidth: whereTable.cellWidth
                        spacing: Translation.spacingNone

                        QQC2.Label {
                            textFormat: Text.PlainText
                            readonly property string nodeId: cell.monitor?.id ?? ""
                            objectName: "layouts-where-monitor-" + line.modelData.key + "-" + cell.modelData.key
                            Layout.fillWidth: true
                            visible: cell.monitor !== null && (group.compact ? cell.monitor.visibleCompact : cell.monitor.visibleWide)
                            text: Ui.text(cell.monitor)
                            font: Kirigami.Theme.smallFont
                            color: Ui.mutedText
                            Accessible.ignored: true
                        }

                        ArtworkView {
                            objectName: "layouts-where-picture-" + line.modelData.key + "-" + cell.modelData.key
                            readonly property var picture: Ui.part(cell.modelData, "preview")
                            readonly property string nodeId: picture?.id ?? ""
                            visible: picture !== null
                            Layout.fillWidth: true
                            Layout.maximumWidth: picture?.preview?.capWidth || cell.width
                            // A height between two pixels would blur the whole picture.
                            Layout.preferredHeight: Math.round(width * (picture?.preview?.aspect ?? 0))
                            pictureKey: picture?.preview?.artwork ?? null
                            dark: group.dark
                            contrast: group.contrast
                            reducedMotion: Translation.lessMotion
                            Accessible.ignored: true
                        }

                        ChoiceBox {
                            objectName: "layouts-where-" + line.modelData.key + "-" + cell.modelData.key
                            readonly property string nodeId: cell.choice ? cell.choice.id : ""
                            Layout.fillWidth: true
                            Accessible.name: cell.choice ? (cell.choice.accessibleName ?? Ui.text(cell.choice)) : ""
                            model: cell.choice ? cell.choice.options.map(option => option.text) : []
                            selected: cell.choice ? (cell.choice.selected ?? -1) : -1
                            onActivated: index => group.controller.choose(cell.choice.id, index)
                        }
                    }
                }
            }
        }
    }

    // Why a change of "Where to use" was refused.
    QQC2.Label {
        textFormat: Text.PlainText
        readonly property string nodeId: error?.id ?? ""
        objectName: "layouts-where-error"
        Layout.fillWidth: true
        readonly property var error: Ui.part(group.where, "error")
        visible: error !== null
        wrapMode: Text.Wrap
        color: Translation.stateText(Kirigami.Theme.negativeTextColor)
        text: Ui.text(error)
        Accessible.role: Accessible.AlertMessage
        Accessible.name: text
    }
}
