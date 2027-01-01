// SPDX-License-Identifier: GPL-3.0-or-later
// Permission level controls from the row's heading, description, levels, and controller.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import app.tesseratiling.tessera

Item {
    id: levelsRow
    required property var node
    required property var drawn
    required property var copyGap
    required property var heading
    required property var description
    required property var levels
    required property var controller
    readonly property bool flow: false
    readonly property real padInline: levelsRow.drawn && levelsRow.drawn.card ? levelsRow.drawn.card.paddingInline : 0
    readonly property real padBlock: levelsRow.drawn && levelsRow.drawn.card ? levelsRow.drawn.card.paddingBlock : 0
    implicitHeight: Math.max(levelsLine.implicitHeight + 2 * padBlock, Ui.measure(levelsRow.node.minHeight))
    GridLayout {
        id: levelsLine
        readonly property bool across: ShellActions.formRowAcross(levelsRow.node.axis === "horizontal", Ui.compact, levelsRow.node.stack === true, false)
        columns: across ? 2 : 1
        x: levelsRow.padInline
        y: (levelsRow.implicitHeight - implicitHeight) / 2
        width: levelsRow.width - 2 * levelsRow.padInline
        columnSpacing: Ui.space(levelsRow.node.gap)
        rowSpacing: Ui.space(levelsRow.node.gap)
        ColumnLayout {
            Layout.fillWidth: true
            spacing: Ui.space(levelsRow.copyGap)
            QQC2.Button {
                id: subject
                objectName: levelsRow.heading?.id ?? ""
                flat: true
                text: Ui.text(levelsRow.heading)
                readonly property bool flush: levelsRow.heading?.flushButton === true
                Binding on leftPadding { when: subject.flush; value: 0 }
                Binding on rightPadding { when: subject.flush; value: 0 }
                Binding on topPadding { when: subject.flush; value: 0 }
                Binding on bottomPadding { when: subject.flush; value: 0 }
                // The KDE style draws the text in the background, so there is no contentItem to measure.
                TextMetrics { id: subjectText; font: subject.font; text: subject.text }
                Binding on implicitWidth { when: subject.flush; value: Math.ceil(subjectText.advanceWidth) }
                onClicked: levelsRow.controller.press(levelsRow.heading.id)
            }
            QQC2.Label {
                objectName: levelsRow.description?.id ?? ""
                textFormat: Text.PlainText
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: Ui.text(levelsRow.description)
            }
        }
        Flow {
            id: levelsFlow
            Layout.fillWidth: !levelsLine.across
            Layout.alignment: Ui.alignment(levelsRow.node, levelsLine.across)
            readonly property bool shared: Ui.compact && Ui.part(levelsRow.node, "level").sharesLine
            // The width each segment needs by itself, in order.
            readonly property string own: {
                const widths = [];
                for (const part of children) {
                    if (part.own !== undefined)
                        widths.push(Math.ceil(part.own));
                }
                return JSON.stringify(widths);
            }
            Repeater {
                model: levelsRow.levels
                ActionButton {
                    required property var modelData
                    required property int index
                    readonly property real own: Math.max(implicitWidth, Ui.measure(modelData.size))
                    width: levelsFlow.shared ? ShellActions.segmentWidth(levelsFlow.own, levelsFlow.width, index) : own
                    // `Ui.redraw` gives the focus back by this name.
                    objectName: modelData.id
                    text: Ui.text(modelData)
                    checked: modelData.checked === true
                    checkable: true
                    level: true
                    metrics: levelsRow.drawn.button
                    Accessible.name: Ui.text(levelsRow.heading) + " " + text
                    // Qt clears the mark on a press; the page decides which level is chosen.
                    onClicked: {
                        checked = Qt.binding(() => modelData.checked === true);
                        levelsRow.controller.press(modelData.id);
                    }
                }
            }
        }
    }
}
