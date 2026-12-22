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

ColumnLayout {
    readonly property string nodeId: where?.id ?? ""
    id: group
    // The node of the group, the table it declares, the compact form of the window and the
    // controller that carries what the reader did back.
    required property var where
    required property var table
    required property var head
    property bool dark: false
    required property bool compact
    required property var controller

    objectName: "layouts-where"
    Layout.fillWidth: true
    visible: group.where !== null
    spacing: Ui.space(group.where ? group.where.gap : null)

    // The title with its rule, as the other groups of the page draw theirs.
    GroupHeading {
        objectName: "layouts-where-heading"
        Layout.fillWidth: true
        title: Ui.text(group.where)
    }

    FormListCard {
        readonly property string nodeId: Ui.part(group.where, "form")?.id ?? ""
        Layout.fillWidth: true
        Repeater {
            model: Ui.parts(Ui.part(group.where, "form"), "row")

            // The label, the switch and its hint on one line, as row.
            RowLayout {
                readonly property string nodeId: modelData?.id ?? ""
                id: switchRow

                required property var modelData
                readonly property var control: Ui.part(modelData, "control")
                readonly property var description: Ui.part(modelData, "description")
                objectName: "layouts-switch-row-" + modelData.key
                Layout.fillWidth: true
                spacing: Translation.values.spacingRelated

                // The label stands in the left 40 % of the line, flush right, as every form row.
                QQC2.Label {
                    objectName: "layouts-switch-label-" + switchRow.modelData.key
                    Layout.preferredWidth: Math.floor((group.width - switchRow.spacing) * Translation.values.measureFormLabelPercent / 100)
                    Layout.minimumWidth: 0
                    horizontalAlignment: Text.AlignRight
                    wrapMode: Text.Wrap
                    text: Ui.text(switchRow.control)
                    Accessible.ignored: true
                }

                PillSwitch {
                    id: toggle

                    objectName: "layouts-switch-" + switchRow.modelData.key
                    readonly property string nodeId: switchRow.control ? switchRow.control.id : ""
                    readonly property string anchorKey: switchRow.modelData.key
                    Accessible.name: Ui.text(switchRow.control)
                    onToggled: {
                        group.controller.toggle(switchRow.control.id, checked);
                        checked = Qt.binding(() => switchRow.control !== null && switchRow.control.checked === true);
                    }
                    Binding on checked {
                        value: switchRow.control !== null && switchRow.control.checked === true
                        restoreMode: Binding.RestoreNone
                    }
                }

                QQC2.Label {
                    readonly property string nodeId: switchRow.description?.id ?? ""
                    objectName: "layouts-switch-help-" + switchRow.modelData.key
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    wrapMode: Text.Wrap
                    color: Ui.mutedText
                    text: Ui.text(switchRow.description)
                }
            }
        }
    }

    // The table: the monitors across (named only when there are several), one line for
    // each area with a choice of layout in each cell.
    ColumnLayout {
        readonly property string nodeId: group.table?.id ?? ""
        id: whereTable
        objectName: "layouts-where-table"
        Layout.fillWidth: true
        // The table stops at the width of the cycle above it: its rows pair each area with its
        // choice instead of stretching the choice to the far edge of the window.
        Layout.maximumWidth: JSON.parse(ShellActions.splitCells(false)).maxWidth * 2 + Translation.values.spacingControlPadH
        spacing: Translation.values.spacingTight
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
            visible: group.head !== null && !group.compact
            spacing: Translation.values.spacingTight
            readonly property var columns: Ui.parts(group.head, "column")

            Item {
                objectName: "layouts-where-head-spacer"
                Layout.preferredWidth: whereTable.cellWidth
            }

            Repeater {
                model: headRow.columns

                QQC2.Label {
                    readonly property string nodeId: modelData?.id ?? ""
                    required property var modelData
                    objectName: "layouts-where-column-" + modelData.key
                    Layout.fillWidth: true
                    Layout.preferredWidth: whereTable.cellWidth
                    elide: Text.ElideRight
                    font.weight: Font.DemiBold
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
                columns: ShellActions.whereLineColumns(group.compact && line.modelData.stack, cells.length)
                columnSpacing: Translation.values.spacingTight
                rowSpacing: Translation.values.spacingTight

                QQC2.Label {
                    objectName: "layouts-where-area-" + line.modelData.key
                    Layout.preferredWidth: group.compact ? -1 : whereTable.cellWidth
                    Layout.fillWidth: group.compact
                    wrapMode: Text.Wrap
                    font.weight: Font.DemiBold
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
                            readonly property string nodeId: cell.monitor?.id ?? ""
                            objectName: "layouts-where-monitor-" + line.modelData.key + "-" + cell.modelData.key
                            Layout.fillWidth: true
                            visible: group.compact && cell.monitor !== null
                            text: Ui.text(cell.monitor)
                            font: Kirigami.Theme.smallFont
                            color: Ui.mutedText
                            Accessible.ignored: true
                        }

                        Image {
                            readonly property var picture: Ui.part(cell.modelData, "preview")
                            readonly property string nodeId: picture?.id ?? ""
                            readonly property var selected: cell.choice?.options[cell.choice.selected]
                            visible: picture !== null
                            Layout.fillWidth: true
                            Layout.maximumWidth: picture?.preview?.capWidth || cell.width
                            Layout.preferredHeight: width * (picture?.preview?.aspect ?? 0)
                            fillMode: Image.PreserveAspectFit
                            source: picture && selected ? group.controller.preview(selected.key, group.dark) : ""
                        }

                        ChoiceBox {
                            objectName: "layouts-where-" + line.modelData.key + "-" + cell.modelData.key
                            readonly property string nodeId: cell.choice ? cell.choice.id : ""
                            Layout.fillWidth: true
                            Accessible.name: cell.choice ? (cell.choice.accessibleName ?? Ui.text(cell.choice)) : ""
                            model: cell.choice ? cell.choice.options.map(option => option.text) : []
                            currentIndex: cell.choice ? (cell.choice.selected ?? -1) : -1
                            onActivated: index => group.controller.choose(cell.choice.id, index)
                        }
                    }
                }
            }
        }
    }

    // Why a change of "Where to use" was refused.
    QQC2.Label {
        readonly property string nodeId: error?.id ?? ""
        objectName: "layouts-where-error"
        Layout.fillWidth: true
        readonly property var error: Ui.part(group.where, "error")
        visible: error !== null
        wrapMode: Text.Wrap
        color: Kirigami.Theme.negativeTextColor
        text: Ui.text(error)
        Accessible.role: Accessible.AlertMessage
        Accessible.name: text
    }
}
