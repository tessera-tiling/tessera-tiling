// SPDX-License-Identifier: GPL-3.0-or-later
// RuleTester.qml
// Which rule does what to a window: the first open window is tested until another is picked,
// and the verdict says what the rules do to it. The tester node and the controller that
// chooses the window are the ones the page hands over.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.Frame {
    readonly property string nodeId: node?.id ?? ""
    id: tester
    objectName: "rules-tester"
    // The node the page declares for the test, and the controller that chooses the window.
    required property var node
    required property var controller
    required property var drawn

    readonly property var labelNode: Ui.part(node, "label")
    readonly property var verdictNode: Ui.part(node, "verdict")
    readonly property var linesNode: Ui.part(verdictNode, "lines")
    readonly property var glyphNode: Ui.part(verdictNode, "glyph")
    // The rule that decides the verdict; none when no rule does.
    readonly property var chainNode: Ui.part(linesNode, "chain")
    readonly property var trailNode: Ui.part(chainNode, "trail")
    readonly property var editNode: Ui.part(chainNode, "edit-rule")
    readonly property var verdictLines: linesNode ? Ui.parts(linesNode, "line") : Ui.parts(verdictNode, "line")

    Layout.fillWidth: true
    visible: node !== null
    // The core's `Look::Tester` box pads the card; the page hands its values over as `drawn`.
    padding: drawn ? drawn.tester.padding : 0

    background: Rectangle {
        radius: Translation.values.measureCardRadius
        color: "transparent"
        border.width: Translation.values.measureCardBorder
        border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutline)
    }
    contentItem: ColumnLayout {
        spacing: tester.drawn ? tester.drawn.tester.gap : 0
        QQC2.Label {
            textFormat: Text.PlainText
            readonly property string nodeId: tester.labelNode?.id ?? ""
            Layout.fillWidth: true
            // The core's `Look::TesterTitle` least height; the line sits in the middle of it.
            Layout.preferredHeight: Math.max(implicitHeight, tester.labelNode && tester.labelNode.lookBox ? tester.labelNode.lookBox.minHeight ?? 0 : 0)
            verticalAlignment: Text.AlignVCenter
            text: Ui.text(tester.labelNode) || Ui.text(tester.node)
            font.weight: tester.drawn ? tester.drawn.tester.titleWeight : Font.Normal
            wrapMode: Text.Wrap
            Accessible.ignored: true
        }
        ChoiceBox {
            readonly property string nodeId: choice?.id ?? ""
            objectName: "rules-test"
            Layout.preferredHeight: Translation.values.measureControlHeight
            Layout.fillWidth: true
            readonly property var choice: Ui.part(tester.node, "window")
            enabled: choice ? choice.enabled : false
            // Blank until a window is offered; it has the name of the node.
            Accessible.name: choice && choice.accessibleName ? choice.accessibleName : Ui.text(choice)
            model: choice ? choice.options.map(option => option.text) : []
            selected: choice ? (choice.selected ?? -1) : -1
            onActivated: index => tester.controller.choose(choice.id, index)
        }
        // What the rules do to the window: what happens, and why.
        QQC2.Frame {
            readonly property string nodeId: tester.verdictNode?.id ?? ""
            objectName: "rules-verdict-panel"
            visible: tester.verdictNode !== null
            // The words of the result. A new result is said; the one a page opens with is not.
            readonly property string spoken: tester.verdictNode?.accessibleName ?? ""
            property string last: ""
            onSpokenChanged: {
                if (last !== "" && spoken !== "")
                    Accessible.announce(spoken, Accessible.Polite);
                last = spoken;
            }
            Accessible.role: Accessible.StatusBar
            Accessible.name: spoken
            Layout.fillWidth: true
            topPadding: tester.drawn ? tester.drawn.verdict.paddingBlock : 0
            bottomPadding: tester.drawn ? tester.drawn.verdict.paddingBlock : 0
            leftPadding: tester.drawn ? tester.drawn.verdict.paddingInline : 0
            rightPadding: tester.drawn ? tester.drawn.verdict.paddingInline : 0
            background: Rectangle {
                objectName: "rules-verdict-fill"
                radius: Translation.measureControlRadius
                // The accent-soft fill at every level: the live accent mixed toward the
                // live window background. The level stays on the glyph and lines below.
                color: Qt.tint(Translation.colorWindowBackground, Qt.alpha(Translation.colorAccent, Translation.values.opacityVerdictAccent))
                border.width: Translation.values.measureCardBorder
                border.color: Qt.alpha(
                    tester.verdictNode && tester.verdictNode.levelColor === "success"
                        ? Translation.colorSuccess
                        : Translation.colorDanger,
                    Translation.opacityPillOutline
                )
            }
            contentItem: RowLayout {
                spacing: tester.drawn ? tester.drawn.verdict.gap : 0

                SymbolIcon {
                    readonly property string nodeId: tester.glyphNode?.id ?? ""
                    objectName: "rules-verdict-glyph"
                    visible: tester.glyphNode !== null
                    Layout.alignment: Qt.AlignTop
                    art: tester.glyphNode?.symbolArt ?? null
                    symbol: tester.glyphNode?.symbol ?? ""
                }

                ColumnLayout {
                    readonly property string nodeId: tester.linesNode?.id ?? ""
                    Layout.fillWidth: true
                    spacing: tester.linesNode && tester.linesNode.lookBox ? tester.linesNode.lookBox.gap ?? 0 : 0

                    Flow {
                        readonly property string nodeId: tester.chainNode ? tester.chainNode.id : ""
                        Layout.fillWidth: true
                        visible: tester.chainNode !== null
                        spacing: Ui.space(tester.chainNode ? tester.chainNode.gap : null)
                        QQC2.Label {
                            textFormat: Text.PlainText
                            objectName: "rules-verdict-trail"
                            readonly property string nodeId: tester.trailNode ? tester.trailNode.id : ""
                            width: Math.min(implicitWidth, parent.width)
                            height: Math.max(implicitHeight, editRule.height)
                            verticalAlignment: Text.AlignVCenter
                            wrapMode: Text.Wrap
                            text: Ui.text(tester.trailNode)
                        }
                        QQC2.Button {
                            id: editRule
                            objectName: "rules-verdict-edit-rule"
                            readonly property string nodeId: tester.editNode ? tester.editNode.id : ""
                            text: Ui.text(tester.editNode)
                            Accessible.name: text
                            onClicked: tester.controller.press(tester.editNode.id)
                        }
                    }

                    Repeater {
                        model: tester.verdictLines
                        // The bold label and its detail ("— why") run on one line, wrapping together.
                        Flow {
                            readonly property string nodeId: modelData?.id ?? ""
                            required property var modelData
                            readonly property real least: modelData.lookBox ? modelData.lookBox.minHeight ?? 0 : 0
                            Layout.fillWidth: true
                            // The core's `Look::VerdictLine` height: a line is never lower than it.
                            Layout.preferredHeight: Math.max(childrenRect.height, least)
                            spacing: Translation.values.spacingTight
                            QQC2.Label {
                                textFormat: Text.PlainText
                                readonly property string nodeId: Ui.part(modelData, "what")?.id ?? ""
                                objectName: "rules-verdict-" + modelData.key
                                width: Math.min(implicitWidth, parent.width)
                                height: Math.max(implicitHeight, parent.least)
                                verticalAlignment: Text.AlignVCenter
                                wrapMode: Text.Wrap
                                font.weight: tester.drawn ? tester.drawn.verdict.labelWeight : Font.Normal
                                text: Ui.text(Ui.part(modelData, "what"))
                            }
                            QQC2.Label {
                                textFormat: Text.PlainText
                                readonly property string nodeId: Ui.part(modelData, "why")?.id ?? ""
                                objectName: "rules-verdict-why-" + modelData.key
                                width: Math.min(implicitWidth, parent.width)
                                height: Math.max(implicitHeight, parent.least)
                                verticalAlignment: Text.AlignVCenter
                                wrapMode: Text.Wrap
                                color: Ui.mutedText
                                text: Ui.text(Ui.part(modelData, "why"))
                            }
                        }
                    }
                }
            }
        }
        QQC2.Label {
            textFormat: Text.PlainText
            readonly property string nodeId: Ui.part(tester.node, "none")?.id ?? ""
            objectName: "rules-test-none"
            Layout.fillWidth: true
            visible: Ui.part(tester.node, "none") !== null
            wrapMode: Text.Wrap
            color: Ui.mutedText
            text: Ui.text(Ui.part(tester.node, "none"))
        }
    }
}
