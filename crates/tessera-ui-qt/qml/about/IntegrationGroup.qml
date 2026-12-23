// SPDX-License-Identifier: GPL-3.0-or-later
// IntegrationGroup.qml
// The opt-in integration of the session: its heading over a ruled card (what it is, the state
// it is in), and the changes that state offers under the card. The node of the group, the
// result of the last change, the drawn values and the controller that carries the press back are
// the ones the page hands over. The card is drawn as the Session card is: padded rows, a rule between them.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

ColumnLayout {
    id: group
    readonly property string nodeId: integration?.id ?? ""
    readonly property bool placesItself: true
    // The node of the group, the result of the last change and the controller that carries the
    // press back.
    required property var integration
    required property var result
    required property var controller
    required property var drawn

    objectName: "about-integration"
    Layout.fillWidth: true
    visible: group.integration !== null
    spacing: Translation.values.spacingTight
    // The rows of the group stand in its card.
    readonly property var card: Ui.part(group.integration, "card")
    readonly property var cardShape: group.drawn ? group.drawn.card : null
    readonly property real padInline: cardShape ? cardShape.paddingInline : 0
    readonly property real padBlock: cardShape ? cardShape.paddingBlock : 0
    readonly property var rows: [Ui.part(group.card, "title"), Ui.part(group.card, "state")].filter(row => row !== null)

    GroupHeading {
        objectName: "about-integration-heading"
        Layout.fillWidth: true
        title: Ui.text(group.integration)
    }

    Item {
        id: cardBox
        objectName: "about-integration-card"
        Layout.fillWidth: true
        implicitHeight: rowsColumn.implicitHeight

        CardSegment {
            position: "only"
            card: group.cardShape
        }

        ColumnLayout {
            id: rowsColumn
            anchors.fill: parent
            anchors.leftMargin: group.padInline
            anchors.rightMargin: group.padInline
            spacing: Translation.spacingNone

            Repeater {
                model: group.rows

                ColumnLayout {
                    required property var modelData
                    required property int index
                    Layout.fillWidth: true
                    spacing: Translation.spacingNone

                    // The rule runs card edge to card edge, over the padding of the rows.
                    Kirigami.Separator {
                        visible: index > 0
                        Layout.fillWidth: true
                        Layout.leftMargin: -(group.padInline - (group.cardShape ? group.cardShape.borderWidth : 0))
                        Layout.rightMargin: Layout.leftMargin
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.topMargin: group.padBlock
                        Layout.bottomMargin: group.padBlock
                        Layout.minimumHeight: Math.max(0, Translation.values.measureMinRowHeight - 2 * group.padBlock)
                        spacing: Translation.spacingHairline

                        QQC2.Label {
                            textFormat: Text.PlainText
                            objectName: "about-integration-" + modelData.name
                            Layout.fillWidth: true
                            text: Ui.text(modelData)
                            font.pointSize: Translation.fontPointSizeBody
                            wrapMode: Text.Wrap
                            Accessible.name: text
                        }

                        QQC2.Label {
                            textFormat: Text.PlainText
                            objectName: "about-integration-description"
                            readonly property var node: Ui.part(modelData, "description")
                            Layout.fillWidth: true
                            visible: node !== null
                            text: Ui.text(node)
                            font.pointSize: Translation.fontPointSizeBody
                            color: Qt.alpha(Ui.textColor, Translation.opacityDescription)
                            wrapMode: Text.Wrap
                            Accessible.name: text
                        }
                    }
                }
            }
        }
    }

    RowLayout {
        objectName: "about-integration-actions"
        Layout.alignment: Ui.alignment(group.integration, false)
        spacing: Translation.values.spacingRelated

        Repeater {
            model: Ui.parts(group.integration, "action")

            OutlineButton {
                required property var modelData
                objectName: "about-integration-" + modelData.key
                text: Ui.text(modelData)
                enabled: modelData.enabled
                Accessible.name: text
                onClicked: group.controller.press(modelData.id)
            }
        }
    }

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "about-integration-result"
        Layout.fillWidth: true
        visible: group.result !== undefined && group.result !== ""
        text: group.result ?? ""
        font.pointSize: Translation.fontPointSizeBody
        wrapMode: Text.Wrap
        Accessible.name: text
    }
}
