// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import app.tesseratiling.tessera

Item {
    id: row
    required property Item cell
    objectName: "settings-row-" + cell.anchor
    implicitHeight: line.implicitHeight + 2 * padBlock
    height: Math.max(implicitHeight, cell.height)
    readonly property real padInline: cell.drawn && cell.drawn.card ? cell.drawn.card.paddingInline : 0
    readonly property real padBlock: cell.drawn && cell.drawn.card ? cell.drawn.card.paddingBlock : 0

    CardSegment {
        parent: row
        position: cell.slot
        card: cell.drawn ? cell.drawn.card : null
        visible: cell.ownCard
    }

    // Measure both groups before deciding whether the link needs its own line.
    GridLayout {
        id: line
        x: row.padInline
        y: row.padBlock
        width: Math.max(0, row.width - 2 * row.padInline)
        columns: keys.implicitWidth + columnSpacing + link.implicitWidth <= width ? 2 : 1
        columnSpacing: Translation.values.spacingTight
        rowSpacing: columnSpacing

        RowLayout {
            id: keys
            readonly property string nodeId: cell.keys?.id ?? ""
            Layout.alignment: Qt.AlignLeft | Qt.AlignVCenter
            spacing: line.columnSpacing
            QQC2.Label {
                textFormat: Text.PlainText
                readonly property string nodeId: Ui.part(cell.keys, "label")?.id ?? ""
                text: Ui.text(cell.keys ? cell.keys.children.find(child => child.kind === "Info") : null)
                Accessible.name: text
            }

            Repeater {
                model: cell.keys ? cell.keys.children.filter(child => child.keycap).map(key => Ui.text(key)) : []

                RowLayout {
                    required property int index
                    required property string modelData
                    readonly property var cap: cell.drawn.keycap
                    spacing: cap.gap

                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: Ui.parts(cell.keys, "join")[index - 1]?.id ?? ""
                        visible: index > 0
                        text: Translation.values.keyJoin
                        color: Qt.alpha(Ui.textColor, Translation.opacityDescription)
                    }

                    // The key cap the shortcut recorder draws (`kbd`).
                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: Ui.parts(cell.keys, "key")[index]?.id ?? ""
                        objectName: "mouse-drag-keycap-" + index
                        text: modelData
                        font.pointSize: Translation.fontPointSizeBody * cap.textPercent / 100
                        font.weight: Translation.values.weightKeycap
                        color: Ui.textColor
                        leftPadding: cap.paddingInline
                        rightPadding: cap.paddingInline
                        topPadding: cap.paddingBlock
                        bottomPadding: cap.paddingBlock
                        background: Rectangle {
                            objectName: "mouse-drag-keycap-face-" + index
                            radius: cap.radius
                            color: Ui.surfaceBackground
                            border.width: cap.borderWidth
                            border.color: Ui.borderColor
                            Rectangle {
                                objectName: "mouse-drag-keycap-bottom-" + index
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                anchors.margins: cap.borderWidth
                                height: cap.bottomBorderWidth - cap.borderWidth
                                color: Ui.borderColor
                            }
                        }
                    }
                }
            }

        }

        // The arrow is part of the button: the button ends at the padding of the card.
        QQC2.Button {
            id: link
            readonly property string nodeId: cell.keyLink?.id ?? ""
            objectName: row.objectName + "-link"
            Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
            text: Ui.text(cell.keyLink)
            flat: true
            leftPadding: Translation.values.spacingControlPadH
            rightPadding: Translation.values.spacingControlPadH
            implicitHeight: Math.max(Translation.values.measureControlHeight, implicitContentHeight)
            contentItem: Row {
                spacing: line.columnSpacing
                QQC2.Label {
                    textFormat: Text.PlainText
                    anchors.verticalCenter: parent.verticalCenter
                    text: link.text
                    font: link.font
                    color: Ui.textColor
                    Accessible.ignored: true
                }
                SymbolIcon {
                    objectName: "mouse-link-arrow"
                    anchors.verticalCenter: parent.verticalCenter
                    art: cell.keyLink?.symbolArt ?? null
                    symbol: cell.keyLink?.symbol ?? ""
                    Accessible.ignored: true
                }
            }
            background: Rectangle {
                radius: Translation.measureControlRadius
                color: link.down ? Ui.controlPressedBackground : link.hovered ? Ui.controlHoverBackground : "transparent"
                border.width: link.visualFocus ? Translation.values.measureHairline : 0
                border.color: Translation.colorAccent
            }
            Accessible.name: text
            onClicked: cell.controller.press(cell.keyLink.id)
        }
    }
}
